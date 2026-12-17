use cortex_vm::{Object, RuntimeError, Value, Vm};

use crate::collections::check_items;
use crate::text::normalize_text;
use crate::{check_text_size, one, text_arg, type_error};

fn host_error(vm: &Vm, name: &str, error: &str) -> RuntimeError {
    vm.runtime_error(
        "CTX311",
        format!("{name} failed: {error}"),
        "\u{062e}\u{0637}\u{0623} \u{0641}\u{064a} \u{0627}\u{0644}\u{0625}\u{062f}\u{062e}\u{0627}\u{0644}/\u{0627}\u{0644}\u{0625}\u{062e}\u{0631}\u{0627}\u{062c}",
    )
}

pub fn argv0(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    match vm.host().process_name() {
        Some(name) => Ok(vm.alloc_string(name)),
        None => Ok(Value::Null),
    }
}

pub fn process_name(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let Some(name) = vm.host().process_name() else {
        return Ok(Value::Null);
    };
    let base = std::path::Path::new(&name)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or(name);
    let base = base.strip_suffix(".exe").unwrap_or(base.as_str());
    Ok(vm.alloc_string(base.to_string()))
}

pub fn read_line(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    match vm.read_line("") {
        Some(line) => Ok(vm.alloc_string(normalize_text(&line))),
        None => Ok(Value::Null),
    }
}

pub fn read_file(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "read_file")?;
    let result = vm.host().read_file(&path);
    let contents = normalize_text(&result.map_err(|error| host_error(vm, "read_file", &error))?);
    check_text_size(vm, &contents, "read_file")?;
    Ok(vm.alloc_string(contents))
}

pub fn write_file(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "write_file")?;
    let contents = text_arg(vm, args, 1, "write_file")?;
    let result = vm.host().write_file(&path, &contents);
    result.map_err(|error| host_error(vm, "write_file", &error))?;
    Ok(Value::Null)
}

pub fn append_file(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "append_file")?;
    let contents = text_arg(vm, args, 1, "append_file")?;
    let result = vm.host().append_file(&path, &contents);
    result.map_err(|error| host_error(vm, "append_file", &error))?;
    Ok(Value::Null)
}

pub fn file_exists(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "file_exists")?;
    Ok(Value::Bool(vm.host().file_exists(&path)))
}

pub fn read_dir(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "read_dir")?;
    let entries = vm
        .host()
        .read_dir(&path)
        .map_err(|error| host_error(vm, "read_dir", &error))?;
    check_items(vm, entries.len(), "read_dir")?;
    let mut values = Vec::with_capacity(entries.len());
    for name in entries {
        values.push(vm.alloc_string(name));
    }
    Ok(vm.alloc_object_value(Object::List(values)))
}

pub fn stat(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "stat")?;
    let info = vm
        .host()
        .stat(&path)
        .map_err(|error| host_error(vm, "stat", &error))?;
    let entries = vec![
        (
            vm.alloc_string("kind".to_string()),
            vm.alloc_string(info.kind),
        ),
        (
            vm.alloc_string("size".to_string()),
            Value::Int(info.size as i64),
        ),
        (
            vm.alloc_string("mtime".to_string()),
            Value::Int(info.mtime as i64),
        ),
    ];
    Ok(vm.alloc_object_value(Object::Dict(entries.into())))
}

pub fn env(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let name = text_arg(vm, args, 0, "env")?;
    match vm.host().env(&name) {
        Some(value) => Ok(vm.alloc_string(value)),
        None => Ok(Value::Null),
    }
}

pub fn args(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let items = vm.host().args();
    let mut values = Vec::with_capacity(items.len());
    for item in items {
        values.push(vm.alloc_string(item));
    }
    Ok(vm.alloc_object_value(Object::List(values)))
}

pub fn sleep(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let seconds = match one(vm, args)? {
        Value::Int(value) => *value as f64,
        Value::Float(value) => *value,
        _ => return Err(type_error(vm, "sleep expects a number")),
    };
    let ms = if seconds.is_finite() && seconds > 0.0 {
        (seconds * 1000.0).min(u64::MAX as f64) as u64
    } else {
        0
    };
    vm.host().sleep_ms(ms);
    Ok(Value::Null)
}

pub fn exit(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let code = match args.first() {
        None => 0,
        Some(Value::Int(value)) => *value as i32,
        Some(Value::Float(value)) => *value as i32,
        Some(_) => return Err(type_error(vm, "exit expects a number")),
    };
    vm.host().set_exit_code(code);
    Err(RuntimeError {
        code: cortex_vm::EXIT_CODE,
        message_en: code.to_string(),
        message_ar: String::new(),
        line: 0,
        column: 1,
        stack: Vec::new(),
        payload: None,
    })
}
