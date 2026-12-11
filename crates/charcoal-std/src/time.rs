use std::time::{SystemTime, UNIX_EPOCH};

use charcoal_vm::{RuntimeError, Value, Vm};

pub fn now_ms(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let _ = vm;
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);
    Ok(Value::Int(millis))
}

pub fn now_s(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let _ = vm;
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    Ok(Value::Int(seconds))
}
