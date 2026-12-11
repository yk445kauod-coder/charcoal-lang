use std::cell::RefCell;
use std::rc::Rc;

use charcoal_bytecode::compile;
use charcoal_syntax::lexer::lex;
use charcoal_syntax::parser::parse;
pub use charcoal_vm::Value;
use charcoal_vm::{Host, RuntimeError, Vm};

#[derive(Clone, Default)]
pub struct Capture {
    pub out: Rc<RefCell<String>>,
}

impl Host for Capture {
    fn write(&mut self, text: &str) {
        self.out.borrow_mut().push_str(text);
    }

    fn read_line(&mut self, _prompt: &str) -> Option<String> {
        None
    }
}

pub fn run(src: &str) -> (String, Result<Value, RuntimeError>) {
    let parsed = parse(lex(src, 0).tokens, 0);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let module = compile(&parsed.program, "test").expect("compile");
    let capture = Capture::default();
    let mut vm = Vm::new(module, Box::new(capture.clone()));
    let result = vm.run();
    (capture.out.borrow().clone(), result)
}
