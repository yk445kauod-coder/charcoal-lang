use cortex_runtime::compile_source;
use cortex_std::Stdlib;
use cortex_vm::{Host, Value, Vm};

#[derive(Default)]
struct TestHost;

impl Host for TestHost {
    fn write(&mut self, _text: &str) {}
    fn read_line(&mut self, _prompt: &str) -> Option<String> {
        None
    }
}

#[test]
fn calls_a_named_function_after_run() {
    let module = compile_source(
        "func add a b { return a + b }\nshow \"ready\"\n",
        "t.cortex",
    )
    .unwrap();
    let mut vm = Vm::new(module, Box::new(TestHost));
    Stdlib::install(&mut vm);
    vm.run().unwrap();
    let value = vm
        .call_named("add", &[Value::Int(2), Value::Int(3)])
        .unwrap();
    assert_eq!(value, Value::Int(5));
}

#[test]
fn preserves_globals_between_calls() {
    let module = compile_source("count = 5\nfunc get { return count }\n", "t.cortex").unwrap();
    let mut vm = Vm::new(module, Box::new(TestHost));
    Stdlib::install(&mut vm);
    vm.run().unwrap();
    assert_eq!(vm.call_named("get", &[]).unwrap(), Value::Int(5));
    assert_eq!(vm.call_named("get", &[]).unwrap(), Value::Int(5));
}

#[test]
fn unknown_function_is_an_error() {
    let module = compile_source("show 1\n", "t.cortex").unwrap();
    let mut vm = Vm::new(module, Box::new(TestHost));
    Stdlib::install(&mut vm);
    vm.run().unwrap();
    assert!(vm.call_named("missing", &[]).is_err());
}
