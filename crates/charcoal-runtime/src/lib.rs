#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use charcoal_bytecode::compile;
use charcoal_semantic::resolve;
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
    let resolved = resolve(&parsed.program);
    if !resolved.diagnostics.is_empty() {
        return Err(resolved.diagnostics);
    }
    compile(&parsed.program, name)
}

pub fn run_module(module: charcoal_bytecode::Module) -> Result<RunResult, Vec<Diagnostic>> {
    let host = CaptureHost::default();
    let capture = host.clone();
    let mut vm = Vm::new(module, Box::new(host));
    Stdlib::install(&mut vm);
    match vm.run() {
        Ok(value) => Ok(RunResult {
            output: capture.out.borrow().clone(),
            value,
        }),
        Err(error) => Err(vec![runtime_diagnostic(error)]),
    }
}

pub fn run_source(source: &str, name: &str) -> Result<RunResult, Vec<Diagnostic>> {
    run_module(compile_source(source, name)?)
}

pub fn check_source(source: &str, _name: &str) -> CheckResult {
    let lexed = lex(source, 0);
    let mut diagnostics = lexed.diagnostics;
    let parsed = parse(lexed.tokens, 0);
    diagnostics.extend(parsed.diagnostics);
    let resolved = resolve(&parsed.program);
    diagnostics.extend(resolved.diagnostics);
    CheckResult { diagnostics }
}

fn runtime_diagnostic(error: RuntimeError) -> Diagnostic {
    Diagnostic {
        code: error.code,
        severity: Severity::Error,
        message_en: error.message_en,
        message_ar: error.message_ar,
        span: Span {
            source: 0,
            start: 0,
            end: 0,
        },
        hint: if error.stack.is_empty() {
            None
        } else {
            Some(error.stack.join(" -> "))
        },
    }
}
