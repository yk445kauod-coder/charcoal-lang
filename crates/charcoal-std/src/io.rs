use charcoal_vm::{RuntimeError, Value, Vm};

pub fn read_line(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    match vm.read_line("") {
        Some(line) => Ok(vm.alloc_string(line)),
        None => Ok(Value::Null),
    }
}
