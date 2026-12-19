use std::cell::RefCell;
use std::rc::Rc;

use cortex_bytecode::compile;
use cortex_syntax::lexer::lex;
use cortex_syntax::parser::parse;
pub use cortex_vm::Value;
use cortex_vm::{Host, Object, RuntimeError, Vm};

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

#[allow(dead_code)]
pub fn run(src: &str) -> (String, Result<Value, RuntimeError>) {
    run_with(src, |_| {})
}

pub fn run_with(
    src: &str,
    configure: impl FnOnce(&mut Vm),
) -> (String, Result<Value, RuntimeError>) {
    let parsed = parse(lex(src, 0).tokens, 0);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let module = compile(&parsed.program, "test").expect("compile");
    let capture = Capture::default();
    let mut vm = Vm::new(module, Box::new(capture.clone()));
    vm.register_native("len", 1, native_len);
    vm.register_native("range", 2, native_range);
    vm.register_native("str", 1, native_str);
    vm.register_native("repeat_text", 2, native_repeat_text);
    configure(&mut vm);
    let result = vm.run();
    (capture.out.borrow().clone(), result)
}

fn native_len(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    match args.first().copied() {
        Some(Value::Obj(id)) => match vm.heap_get(id) {
            Object::Str(text) => Ok(Value::Int(text.chars().count() as i64)),
            Object::List(items) => Ok(Value::Int(items.len() as i64)),
            Object::Dict(entries) | Object::Set(entries) => Ok(Value::Int(entries.len() as i64)),
            _ => Err(vm.runtime_error("CTX302", "len expects a collection", "")),
        },
        _ => Err(vm.runtime_error("CTX302", "len expects a collection", "")),
    }
}

fn native_range(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let start = match args.first() {
        Some(Value::Int(value)) => *value,
        _ => 0,
    };
    let end = match args.get(1) {
        Some(Value::Int(value)) => *value,
        _ => 0,
    };
    let mut items = Vec::new();
    let mut current = start;
    while current < end && items.len() < 1_000_000 {
        items.push(Value::Int(current));
        current += 1;
    }
    Ok(vm.alloc_object_value(Object::List(items)))
}

fn native_str(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = args
        .first()
        .map(|value| vm.value_to_string(*value))
        .unwrap_or_default();
    Ok(vm.alloc_string(text))
}

fn native_repeat_text(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = match args.first() {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::Str(text) => text.clone(),
            _ => String::new(),
        },
        _ => String::new(),
    };
    let count = match args.get(1) {
        Some(Value::Int(value)) => (*value).max(0) as usize,
        _ => 0,
    };
    Ok(vm.alloc_string(text.repeat(count)))
}
