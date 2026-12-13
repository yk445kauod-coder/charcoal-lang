#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::HashSet;
use std::io::{self, Write};
use std::rc::Rc;

use charcoal_semantic::resolve_with_known;
use charcoal_std::Stdlib;
use charcoal_syntax::lexer::lex;
use charcoal_syntax::parser::parse;
use charcoal_syntax::{Diagnostic, Severity, Span};
use charcoal_vm::{Host, RuntimeError, Value, Vm};

#[derive(Debug)]
pub struct RunResult {
    pub output: String,
    pub value: Value,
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
}

impl Host for StdinHost {
    fn write(&mut self, text: &str) {
        self.out.borrow_mut().push_str(text);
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
}

pub fn compile_source(
    source: &str,
    name: &str,
) -> Result<charcoal_bytecode::Module, Vec<Diagnostic>> {
    let lexed = lex(source, 0);
    if !lexed.diagnostics.is_empty() {
        return Err(lexed.diagnostics);
    }
    let parsed = parse(lexed.tokens, 0);
    if !parsed.diagnostics.is_empty() {
        return Err(parsed.diagnostics);
    }
    let resolved = resolve_with_known(&parsed.program, &known_natives());
    if !resolved.diagnostics.is_empty() {
        return Err(resolved.diagnostics);
    }
    charcoal_bytecode::compile_with_source(&parsed.program, name, source)
}

pub fn run_module(module: charcoal_bytecode::Module) -> Result<RunResult, Vec<Diagnostic>> {
    run_module_capture(module).map_err(|failure| failure.diagnostics)
}

pub fn run_module_capture(module: charcoal_bytecode::Module) -> Result<RunResult, RunFailure> {
    run_module_with_source(module, None)
}

pub fn run_source(source: &str, name: &str) -> Result<RunResult, Vec<Diagnostic>> {
    run_source_capture(source, name).map_err(|failure| failure.diagnostics)
}

pub fn run_source_stdin(source: &str, name: &str) -> Result<RunResult, RunFailure> {
    let module = compile_source(source, name).map_err(|diagnostics| RunFailure {
        output: String::new(),
        diagnostics,
    })?;
    run_module_stdin(module)
}

pub fn run_module_stdin(module: charcoal_bytecode::Module) -> Result<RunResult, RunFailure> {
    let host = StdinHost::default();
    let capture = host.out.clone();
    run_module_with_host(module, None, Box::new(host), capture)
}

pub fn run_source_capture(source: &str, name: &str) -> Result<RunResult, RunFailure> {
    let module = compile_source(source, name).map_err(|diagnostics| RunFailure {
        output: String::new(),
        diagnostics,
    })?;
    run_module_with_source(module, Some(source))
}

fn run_module_with_source(
    module: charcoal_bytecode::Module,
    source: Option<&str>,
) -> Result<RunResult, RunFailure> {
    if let Err(diagnostics) = charcoal_bytecode::verify(&module) {
        return Err(RunFailure {
            output: String::new(),
            diagnostics,
        });
    }
    let host = CaptureHost::default();
    let capture = host.out.clone();
    run_module_with_host(module, source, Box::new(host), capture)
}

fn run_module_with_host(
    module: charcoal_bytecode::Module,
    source: Option<&str>,
    host: Box<dyn Host>,
    capture: Rc<RefCell<String>>,
) -> Result<RunResult, RunFailure> {
    let mut vm = Vm::new(module, host);
    Stdlib::install(&mut vm);
    match vm.run() {
        Ok(value) => Ok(RunResult {
            output: capture.borrow().clone(),
            value,
        }),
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
    let resolved = resolve_with_known(&parsed.program, &known_natives());
    diagnostics.extend(resolved.diagnostics);
    CheckResult { diagnostics }
}

fn known_natives() -> HashSet<String> {
    Stdlib::native_names().map(str::to_string).collect()
}

fn runtime_diagnostic(error: RuntimeError, source: Option<&str>) -> Diagnostic {
    let span = source
        .and_then(|text| line_span(text, error.line))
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

fn line_span(source: &str, line: u32) -> Option<Span> {
    if line == 0 {
        return None;
    }
    let mut offset: usize = 0;
    for (index, text) in source.split_inclusive('\n').enumerate() {
        if index + 1 == line as usize {
            let offset = offset as u32;
            return Some(Span {
                source: 0,
                start: offset,
                end: offset,
            });
        }
        offset += text.len();
    }
    None
}
