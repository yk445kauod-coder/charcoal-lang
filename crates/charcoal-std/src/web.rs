//! Web/DOM natives. The browser host renders the HTML, sets the title/CSS,
//! handles routing, localStorage and fetch callbacks; the native host treats
//! them as no-ops so programs still run in the CLI.

use charcoal_vm::{RuntimeError, Value, Vm};

use crate::text_arg;

pub fn render(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let html = text_arg(vm, args, 0, "web_render")?;
    vm.host().web_render(&html);
    Ok(Value::Null)
}

pub fn title(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let title = text_arg(vm, args, 0, "web_title")?;
    vm.host().web_title(&title);
    Ok(Value::Null)
}

pub fn css(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let css = text_arg(vm, args, 0, "web_css")?;
    vm.host().web_css(&css);
    Ok(Value::Null)
}

pub fn route(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let route = vm.host().web_route();
    Ok(vm.alloc_string(route))
}

pub fn storage_get(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let key = text_arg(vm, args, 0, "web_storage_get")?;
    match vm.host().web_storage_get(&key) {
        Some(value) => Ok(vm.alloc_string(value)),
        None => Ok(Value::Null),
    }
}

pub fn storage_set(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let key = text_arg(vm, args, 0, "web_storage_set")?;
    let value = text_arg(vm, args, 1, "web_storage_set")?;
    vm.host().web_storage_set(&key, &value);
    Ok(Value::Null)
}

pub fn fetch(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let url = text_arg(vm, args, 0, "web_fetch")?;
    let on_success = text_arg(vm, args, 1, "web_fetch")?;
    // Two-argument form keeps the old behaviour: both outcomes go to one handler.
    let on_error = if args.len() >= 3 {
        text_arg(vm, args, 2, "web_fetch")?
    } else {
        on_success.clone()
    };
    vm.host().web_fetch(&url, &on_success, &on_error);
    Ok(Value::Null)
}
