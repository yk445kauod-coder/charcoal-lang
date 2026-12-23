#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::{self, Write};
use std::rc::Rc;
use std::time::{Duration, Instant};

use cortex_semantic::resolve_with_known_source;
use cortex_std::Stdlib;
use cortex_syntax::ast::Program;
use cortex_syntax::lexer::lex;
use cortex_syntax::parser::parse;
use cortex_syntax::{Diagnostic, Severity, Span};
use cortex_vm::{Host, ReadLineError, RuntimeError, Value, Vm};

pub use cortex_vm::Host as HostTrait;

#[derive(Debug)]
pub struct RunResult {
    pub output: String,
    pub value: Value,
}

#[derive(Debug)]
pub struct ReplResult {
    pub output: String,
    pub value: Option<String>,
}

#[derive(Debug)]
pub struct RunFailure {
    pub output: String,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug)]
pub struct CheckResult {
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Clone, Debug)]
pub struct RunOptions {
    pub max_heap_bytes: usize,
    pub args: Vec<String>,
    pub timeout: Option<Duration>,
    /// Maximum call depth before CTX312 (default 1000).
    pub max_call_depth: usize,
    /// True when the timeout came from an explicit flag or environment
    /// override; a default batch timeout is cleared by long-running programs.
    pub timeout_hard: bool,
    /// Write program output to stdout as it is produced instead of buffering
    /// it in `RunResult::output`.
    pub stream_output: bool,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            max_heap_bytes: 64 * 1024 * 1024,
            args: Vec::new(),
            timeout: None,
            max_call_depth: 1_000,
            timeout_hard: false,
            stream_output: false,
        }
    }
}

impl RunOptions {
    /// Reads the shared `CORTEX_HEAP` and `CORTEX_TIMEOUT_SECS` overrides used
    /// by the CLI, REPL, IDE child process, debugger and DAP.
    pub fn from_env() -> Self {
        let defaults = Self::default();
        Self {
            max_heap_bytes: std::env::var("CORTEX_HEAP")
                .ok()
                .and_then(|value| parse_byte_count(&value).ok())
                .unwrap_or(defaults.max_heap_bytes),
            args: Vec::new(),
            timeout: std::env::var("CORTEX_TIMEOUT_SECS")
                .ok()
                .and_then(|value| value.parse().ok())
                .map(Duration::from_secs),
            max_call_depth: defaults.max_call_depth,
            timeout_hard: std::env::var("CORTEX_TIMEOUT_SECS").is_ok(),
            stream_output: false,
        }
    }
}

/// Parse a byte count as plain bytes or with a `k`/`kb`/`m`/`mb`/`g`/`gb`
/// suffix. Suffixes are binary multiples (1 mb = 1,048,576 bytes).
pub fn parse_byte_count(input: &str) -> Result<usize, String> {
    let lower = input.trim().to_ascii_lowercase();
    let (digits, multiplier) = [
        ("kib", 1024u128),
        ("mib", 1024 * 1024),
        ("gib", 1024 * 1024 * 1024),
        ("kb", 1024),
        ("mb", 1024 * 1024),
        ("gb", 1024 * 1024 * 1024),
        ("k", 1024),
        ("m", 1024 * 1024),
        ("g", 1024 * 1024 * 1024),
        ("b", 1),
    ]
    .into_iter()
    .find_map(|(suffix, multiplier)| {
        lower
            .strip_suffix(suffix)
            .map(|digits| (digits, multiplier))
    })
    .unwrap_or((lower.as_str(), 1));

    let digits = digits.trim();
    if digits.is_empty() || !digits.chars().all(|ch| ch.is_ascii_digit() || ch == '_') {
        return Err(expected_byte_count(input));
    }
    let value: u128 = digits
        .replace('_', "")
        .parse()
        .map_err(|_| expected_byte_count(input))?;
    let bytes = value
        .checked_mul(multiplier)
        .ok_or_else(|| format!("byte count {input:?} is too large"))?;
    usize::try_from(bytes).map_err(|_| format!("byte count {input:?} is too large"))
}

fn expected_byte_count(input: &str) -> String {
    format!("expected a byte count such as 536870912 or 512mb, got {input:?}")
}

#[derive(Clone, Default)]
struct CaptureHost {
    out: Rc<RefCell<String>>,
}

impl Host for CaptureHost {
    fn write(&mut self, text: &str) {
        self.out.borrow_mut().push_str(text);
    }

    fn read_line(&mut self, _prompt: &str) -> Option<String> {
        None
    }
}

#[derive(Clone, Default)]
struct StdinHost {
    out: Rc<RefCell<String>>,
    args: Vec<String>,
    stream: bool,
}

impl Host for StdinHost {
    fn write(&mut self, text: &str) {
        if self.stream {
            print!("{text}");
            let _ = io::stdout().flush();
        } else {
            self.out.borrow_mut().push_str(text);
        }
    }

    fn read_line(&mut self, prompt: &str) -> Option<String> {
        if !prompt.is_empty() {
            eprint!("{prompt}");
            let _ = io::stdout().flush();
        }
        let mut line = String::new();
        match io::stdin().read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(line.trim_end_matches(['\r', '\n']).to_string()),
        }
    }

    fn read_line_timeout(
        &mut self,
        prompt: &str,
        timeout: Option<std::time::Duration>,
    ) -> Result<Option<String>, ReadLineError> {
        let Some(timeout) = timeout else {
            return Ok(self.read_line(prompt));
        };
        if !prompt.is_empty() {
            eprint!("{prompt}");
            let _ = io::stdout().flush();
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            let result = match io::stdin().read_line(&mut line) {
                Ok(0) | Err(_) => None,
                Ok(_) => Some(line.trim_end_matches(['\r', '\n']).to_string()),
            };
            let _ = sender.send(result);
        });
        match receiver.recv_timeout(timeout) {
            Ok(line) => Ok(line),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(ReadLineError::TimedOut),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Ok(None),
        }
    }

    fn args(&self) -> Vec<String> {
        self.args.clone()
    }

    fn process_name(&self) -> Option<String> {
        std::env::args().next()
    }
}

fn parse_source_legacy(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let lexed = lex(source, 0);
    if !lexed.diagnostics.is_empty() {
        return Err(lexed.diagnostics);
    }
    let parsed = parse(lexed.tokens, 0);
    if !parsed.diagnostics.is_empty() {
        return Err(parsed.diagnostics);
    }
    Ok(parsed.program)
}

#[cfg(feature = "syntax-v2")]
fn parse_source(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let force_legacy = std::env::var("CORTEX_SYNTAX_ENGINE")
        .map(|value| value == "legacy")
        .unwrap_or(false);
    if force_legacy {
        return parse_source_legacy(source);
    }
    let parsed = cortex_syntax_v2::parse(source, 0);
    if !parsed.diagnostics.is_empty() {
        return Err(parsed.diagnostics);
    }
    Ok(parsed.lower_to_legacy())
}

#[cfg(not(feature = "syntax-v2"))]
fn parse_source(source: &str) -> Result<Program, Vec<Diagnostic>> {
    parse_source_legacy(source)
}

pub fn compile_source(
    source: &str,
    name: &str,
) -> Result<cortex_bytecode::Module, Vec<Diagnostic>> {
    let program = parse_source(source)?;
    let resolved = resolve_with_known_source(&program, &known_natives(), Some(source));
    if !resolved.diagnostics.is_empty() {
        return Err(resolved.diagnostics);
    }
    cortex_bytecode::compile_with_source(&program, name, source)
}

pub fn run_module(module: cortex_bytecode::Module) -> Result<RunResult, Vec<Diagnostic>> {
    run_module_capture(module).map_err(|failure| failure.diagnostics)
}

pub fn run_module_capture(module: cortex_bytecode::Module) -> Result<RunResult, RunFailure> {
    run_module_with_source(module, None)
}

pub fn run_source(source: &str, name: &str) -> Result<RunResult, Vec<Diagnostic>> {
    run_source_capture(source, name).map_err(|failure| failure.diagnostics)
}

pub fn run_source_stdin(source: &str, name: &str) -> Result<RunResult, RunFailure> {
    run_source_stdin_with(source, name, RunOptions::default())
}

pub fn run_source_stdin_with(
    source: &str,
    name: &str,
    options: RunOptions,
) -> Result<RunResult, RunFailure> {
    let module = compile_source(source, name).map_err(|diagnostics| RunFailure {
        output: String::new(),
        diagnostics,
    })?;
    run_module_stdin_with_source(module, Some(source), options)
}

/// Compiles and runs `main`, then calls a named top-level function in the same
/// VM. Used by the test runner for `test "name" { ... }` blocks.
pub fn run_source_stdin_function_with(
    source: &str,
    name: &str,
    function: &str,
    options: RunOptions,
) -> Result<RunResult, RunFailure> {
    let module = compile_source(source, name).map_err(|diagnostics| RunFailure {
        output: String::new(),
        diagnostics,
    })?;
    let host = StdinHost {
        args: options.args.clone(),
        stream: options.stream_output,
        ..StdinHost::default()
    };
    let capture = host.out.clone();
    run_module_with_host_options(
        module,
        Some(source),
        Box::new(host),
        capture,
        options,
        Some(function),
    )
}

pub fn run_module_stdin(module: cortex_bytecode::Module) -> Result<RunResult, RunFailure> {
    run_module_stdin_with(module, RunOptions::default())
}

pub fn run_module_stdin_with(
    module: cortex_bytecode::Module,
    options: RunOptions,
) -> Result<RunResult, RunFailure> {
    run_module_stdin_with_source(module, None, options)
}

fn run_module_stdin_with_source(
    module: cortex_bytecode::Module,
    source: Option<&str>,
    options: RunOptions,
) -> Result<RunResult, RunFailure> {
    let host = StdinHost {
        args: options.args.clone(),
        stream: options.stream_output,
        ..StdinHost::default()
    };
    let capture = host.out.clone();
    run_module_with_host_options(module, source, Box::new(host), capture, options, None)
}

pub fn run_source_with_host(
    source: &str,
    name: &str,
    host: Box<dyn Host>,
    options: RunOptions,
) -> Result<RunResult, RunFailure> {
    let module = compile_source(source, name).map_err(|diagnostics| RunFailure {
        output: String::new(),
        diagnostics,
    })?;
    run_module_with_host(module, host, options)
}

pub fn run_module_with_host(
    module: cortex_bytecode::Module,
    host: Box<dyn Host>,
    options: RunOptions,
) -> Result<RunResult, RunFailure> {
    let capture = Rc::new(RefCell::new(String::new()));
    run_module_with_host_options(module, None, host, capture, options, None)
}

pub fn run_source_capture(source: &str, name: &str) -> Result<RunResult, RunFailure> {
    let module = compile_source(source, name).map_err(|diagnostics| RunFailure {
        output: String::new(),
        diagnostics,
    })?;
    run_module_with_source(module, Some(source))
}

/// Builds a VM with the standard library installed.
///
/// Every production entry point must use this constructor; a bare
/// `Vm::new` leaves stdlib natives undefined.
pub fn new_vm(module: cortex_bytecode::Module, host: Box<dyn Host>) -> Vm {
    let mut vm = Vm::new(module, host);
    Stdlib::install(&mut vm);
    vm
}

pub fn compile_source_repl(
    source: &str,
    name: &str,
) -> Result<cortex_bytecode::Module, Vec<Diagnostic>> {
    let program = parse_source(source)?;
    let resolved = resolve_with_known_source(&program, &known_natives(), Some(source));
    if !resolved.diagnostics.is_empty() {
        return Err(resolved.diagnostics);
    }
    cortex_bytecode::compile_repl(&program, name)
}

fn empty_repl_module(name: &str) -> cortex_bytecode::Module {
    cortex_bytecode::Module {
        name: name.to_string(),
        globals: Vec::new(),
        functions: vec![cortex_bytecode::FunctionProto {
            name: "main".to_string(),
            arity: 0,
            param_names: Vec::new(),
            variadic: false,
            defaults: Vec::new(),
            locals: 0,
            constants: Vec::new(),
            code: vec![cortex_bytecode::Op::Null, cortex_bytecode::Op::Return],
            lines: vec![0, 0],
        }],
        main: 0,
    }
}

/// A live REPL session: one VM, one module and one heap across snippets.
pub struct ReplSession {
    module: cortex_bytecode::Module,
    vm: Vm,
    capture: Rc<RefCell<String>>,
    function_indices: HashMap<String, usize>,
    method_indices: HashMap<(String, String), usize>,
    options: RunOptions,
}

impl ReplSession {
    pub fn new(name: &str) -> Self {
        Self::with_options(name, RunOptions::default())
    }

    pub fn with_options(name: &str, options: RunOptions) -> Self {
        let module = empty_repl_module(name);
        let host = CaptureHost::default();
        let capture = host.out.clone();
        let mut vm = new_vm(module, Box::new(host));
        vm.set_memory_limit(options.max_heap_bytes);
        let module = vm.module().clone();
        Self {
            module,
            vm,
            capture,
            function_indices: HashMap::new(),
            method_indices: HashMap::new(),
            options,
        }
    }

    /// Clears values, functions, classes and heap objects, keeping the limits.
    pub fn clear(&mut self) {
        *self = Self::with_options("<repl>", self.options.clone());
    }

    pub fn eval(&mut self, source: &str, name: &str) -> Result<ReplResult, RunFailure> {
        let program = parse_source(source).map_err(|diagnostics| RunFailure {
            output: String::new(),
            diagnostics,
        })?;
        let mut known = known_natives();
        known.extend(self.module.globals.iter().cloned());
        known.extend(self.function_indices.keys().cloned());
        let resolved = resolve_with_known_source(&program, &known, Some(source));
        if !resolved.diagnostics.is_empty() {
            return Err(RunFailure {
                output: String::new(),
                diagnostics: resolved.diagnostics,
            });
        }
        let compiled = cortex_bytecode::compile_repl_incremental(
            &program,
            name,
            source,
            &self.module,
            &self.function_indices,
            &self.method_indices,
        )
        .map_err(|diagnostics| RunFailure {
            output: String::new(),
            diagnostics,
        })?;
        self.module = compiled.module;
        self.function_indices = compiled.function_indices;
        self.method_indices = compiled.method_indices;
        self.vm.replace_module(self.module.clone());
        self.vm.reset_execution();
        self.vm.set_memory_limit(self.options.max_heap_bytes);
        self.vm.set_max_call_depth(self.options.max_call_depth);
        self.vm.set_deadline_kind(
            self.options.timeout.map(|timeout| Instant::now() + timeout),
            self.options.timeout_hard,
        );
        self.capture.borrow_mut().clear();
        match self.vm.run() {
            Ok(value) => {
                let value = if matches!(value, Value::Null) {
                    None
                } else {
                    Some(self.vm.value_to_string(value))
                };
                Ok(ReplResult {
                    output: self.capture.borrow().clone(),
                    value,
                })
            }
            Err(error) => {
                self.vm.reset_execution();
                Err(RunFailure {
                    output: self.capture.borrow().clone(),
                    diagnostics: vec![runtime_diagnostic(error, Some(source))],
                })
            }
        }
    }
}

/// Runs a REPL snippet and formats its final expression value while the VM
/// (and therefore the heap) is still alive.
pub fn run_source_repl(source: &str, name: &str) -> Result<ReplResult, RunFailure> {
    let module = compile_source_repl(source, name).map_err(|diagnostics| RunFailure {
        output: String::new(),
        diagnostics,
    })?;
    if let Err(diagnostics) = cortex_bytecode::verify(&module) {
        return Err(RunFailure {
            output: String::new(),
            diagnostics,
        });
    }
    let host = CaptureHost::default();
    let capture = host.out.clone();
    let options = RunOptions::default();
    let mut vm = new_vm(module, Box::new(host));
    vm.set_memory_limit(options.max_heap_bytes);
    match vm.run() {
        Ok(value) => {
            let value = if matches!(value, Value::Null) {
                None
            } else {
                Some(vm.value_to_string(value))
            };
            Ok(ReplResult {
                output: capture.borrow().clone(),
                value,
            })
        }
        Err(error) => Err(RunFailure {
            output: capture.borrow().clone(),
            diagnostics: vec![runtime_diagnostic(error, Some(source))],
        }),
    }
}

fn run_module_with_source(
    module: cortex_bytecode::Module,
    source: Option<&str>,
) -> Result<RunResult, RunFailure> {
    if let Err(diagnostics) = cortex_bytecode::verify(&module) {
        return Err(RunFailure {
            output: String::new(),
            diagnostics,
        });
    }
    let host = CaptureHost::default();
    let capture = host.out.clone();
    run_module_with_host_options(
        module,
        source,
        Box::new(host),
        capture,
        RunOptions::default(),
        None,
    )
}

fn run_module_with_host_options(
    module: cortex_bytecode::Module,
    source: Option<&str>,
    host: Box<dyn Host>,
    capture: Rc<RefCell<String>>,
    options: RunOptions,
    function: Option<&str>,
) -> Result<RunResult, RunFailure> {
    let mut vm = new_vm(module, host);
    vm.set_memory_limit(options.max_heap_bytes);
    vm.set_max_call_depth(options.max_call_depth);
    vm.set_deadline_kind(
        options.timeout.map(|timeout| Instant::now() + timeout),
        options.timeout_hard,
    );
    let result = match (vm.run(), function) {
        (Ok(_), Some(function)) => vm.call_named(function, &[]),
        (result, _) => result,
    };
    let hook_error = vm.run_exit_hooks();
    match result {
        Ok(value) => match hook_error {
            Some(error) => Err(RunFailure {
                output: capture.borrow().clone(),
                diagnostics: vec![runtime_diagnostic(error, source)],
            }),
            None => Ok(RunResult {
                output: capture.borrow().clone(),
                value,
            }),
        },
        Err(error) => Err(RunFailure {
            output: capture.borrow().clone(),
            diagnostics: vec![runtime_diagnostic(error, source)],
        }),
    }
}

pub fn check_source(source: &str, _name: &str) -> CheckResult {
    let lexed = lex(source, 0);
    let mut diagnostics = lexed.diagnostics;
    let parsed = parse(lexed.tokens, 0);
    diagnostics.extend(parsed.diagnostics);
    let resolved = resolve_with_known_source(&parsed.program, &known_natives(), Some(source));
    diagnostics.extend(resolved.diagnostics);
    CheckResult { diagnostics }
}

fn known_natives() -> HashSet<String> {
    Stdlib::native_names().map(str::to_string).collect()
}

fn runtime_diagnostic(error: RuntimeError, source: Option<&str>) -> Diagnostic {
    let span = source
        .and_then(|text| source_span(text, error.line, error.column))
        .unwrap_or(Span {
            source: 0,
            start: 0,
            end: 0,
        });
    Diagnostic {
        code: error.code,
        severity: Severity::Error,
        message_en: error.message_en,
        message_ar: error.message_ar,
        span,
        line: Some(error.line),
        hint: if error.stack.is_empty() {
            None
        } else {
            Some(format!("stack: {}", error.stack.join(" -> ")))
        },
    }
}

fn source_span(source: &str, line: u32, column: u32) -> Option<Span> {
    if line == 0 {
        return None;
    }
    let mut offset: usize = 0;
    for (index, text) in source.split_inclusive('\n').enumerate() {
        if index + 1 == line as usize {
            let width = text.trim_end_matches(['\r', '\n']).len();
            let column = (column.saturating_sub(1) as usize).min(width);
            let start = offset + column;
            return Some(Span {
                source: 0,
                start: start as u32,
                end: (start + 1) as u32,
            });
        }
        offset += text.len();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::parse_byte_count;

    #[test]
    fn parses_plain_and_suffixed_byte_counts() {
        assert_eq!(parse_byte_count("4096").unwrap(), 4096);
        assert_eq!(parse_byte_count("1_048_576").unwrap(), 1_048_576);
        assert_eq!(parse_byte_count("512mb").unwrap(), 512 * 1024 * 1024);
        assert_eq!(parse_byte_count("512MB").unwrap(), 512 * 1024 * 1024);
        assert_eq!(parse_byte_count("512m").unwrap(), 512 * 1024 * 1024);
        assert_eq!(parse_byte_count("2g").unwrap(), 2 * 1024 * 1024 * 1024);
        assert_eq!(parse_byte_count("4kb").unwrap(), 4096);
    }

    #[test]
    fn rejects_invalid_byte_counts_with_the_expected_format() {
        for input in ["", "12.5mb", "512xb", "-1", "mb"] {
            let error = parse_byte_count(input).unwrap_err();
            assert!(
                error.contains("536870912 or 512mb"),
                "unexpected error for {input:?}: {error}"
            );
        }
    }
}
