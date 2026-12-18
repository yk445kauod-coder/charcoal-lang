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

pub fn read_bytes(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "read_bytes")?;
    let bytes = vm
        .host()
        .read_bytes(&path)
        .map_err(|error| host_error(vm, "read_bytes", &error))?;
    if bytes.len() > crate::MAX_TEXT_BYTES {
        return Err(vm.runtime_error(
            "CTX311",
            "read_bytes: file exceeds the 64 MiB limit",
            "read_bytes: الملف يتجاوز حد 64 ميغابايت",
        ));
    }
    let items = bytes
        .into_iter()
        .map(|byte| Value::Int(byte as i64))
        .collect();
    Ok(vm.alloc_object_value(Object::List(items)))
}

pub fn write_bytes(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "write_bytes")?;
    let items = crate::collections::list_arg(vm, args, 1, "write_bytes")?;
    let mut bytes = Vec::with_capacity(items.len());
    for item in items {
        let Value::Int(byte) = item else {
            return Err(type_error(
                vm,
                "write_bytes expects a list of integers in 0..=255",
            ));
        };
        let byte = u8::try_from(byte).map_err(|_| {
            vm.runtime_error(
                "CTX302",
                "write_bytes expects a list of integers in 0..=255",
                "write_bytes تتوقع قائمة أعداد صحيحة بين 0 و255",
            )
        })?;
        bytes.push(byte);
    }
    vm.host()
        .write_bytes(&path, &bytes)
        .map_err(|error| host_error(vm, "write_bytes", &error))?;
    Ok(Value::Null)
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

pub fn make_dir(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "make_dir")?;
    vm.host()
        .make_dir(&path)
        .map_err(|error| host_error(vm, "make_dir", &error))?;
    Ok(Value::Null)
}

pub fn make_dir_all(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "make_dir_all")?;
    vm.host()
        .make_dir_all(&path)
        .map_err(|error| host_error(vm, "make_dir_all", &error))?;
    Ok(Value::Null)
}

pub fn remove_file(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "remove_file")?;
    vm.host()
        .remove_file(&path)
        .map_err(|error| host_error(vm, "remove_file", &error))?;
    Ok(Value::Null)
}

pub fn rename(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let from = text_arg(vm, args, 0, "rename")?;
    let to = text_arg(vm, args, 1, "rename")?;
    vm.host()
        .rename(&from, &to)
        .map_err(|error| host_error(vm, "rename", &error))?;
    Ok(Value::Null)
}

pub fn copy_file(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let from = text_arg(vm, args, 0, "copy_file")?;
    let to = text_arg(vm, args, 1, "copy_file")?;
    vm.host()
        .copy_file(&from, &to)
        .map_err(|error| host_error(vm, "copy_file", &error))?;
    Ok(Value::Null)
}

pub fn path_join(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let left = text_arg(vm, args, 0, "path_join")?;
    let right = text_arg(vm, args, 1, "path_join")?;
    let joined = std::path::Path::new(&left).join(right);
    Ok(vm.alloc_string(joined.to_string_lossy().into_owned()))
}

pub fn path_dirname(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "path_dirname")?;
    let parent = std::path::Path::new(&path)
        .parent()
        .map(|parent| parent.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(vm.alloc_string(parent))
}

pub fn path_basename(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "path_basename")?;
    let name = std::path::Path::new(&path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(vm.alloc_string(name))
}

pub fn path_ext(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "path_ext")?;
    let extension = std::path::Path::new(&path)
        .extension()
        .map(|extension| extension.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(vm.alloc_string(extension))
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
    if let Some(remaining) = vm.deadline_remaining() {
        if remaining.is_zero() {
            return Err(vm.timeout_error());
        }
        if std::time::Duration::from_millis(ms) > remaining {
            vm.host().sleep_ms(remaining.as_millis() as u64);
            return Err(vm.timeout_error());
        }
    }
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

pub fn atomic_write(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "atomic_write")?;
    let contents = text_arg(vm, args, 1, "atomic_write")?;
    let temporary = format!(
        "{path}.tmp.{}.{}",
        std::process::id(),
        crate::math::next_random()
    );
    if let Err(error) = vm.host().write_file(&temporary, &contents) {
        return Err(host_error(vm, "atomic_write", &error));
    }
    if let Err(error) = vm.host().rename(&temporary, &path) {
        let _ = vm.host().remove_file(&temporary);
        return Err(host_error(vm, "atomic_write", &error));
    }
    Ok(Value::Null)
}

pub fn atomic_write_bytes(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "atomic_write_bytes")?;
    let items = crate::collections::list_arg(vm, args, 1, "atomic_write_bytes")?;
    let mut bytes = Vec::with_capacity(items.len());
    for item in items {
        let Value::Int(byte) = item else {
            return Err(type_error(
                vm,
                "atomic_write_bytes expects a list of integers in 0..=255",
            ));
        };
        bytes.push(u8::try_from(byte).map_err(|_| {
            type_error(
                vm,
                "atomic_write_bytes expects a list of integers in 0..=255",
            )
        })?);
    }
    let temporary = format!(
        "{path}.tmp.{}.{}",
        std::process::id(),
        crate::math::next_random()
    );
    if let Err(error) = vm.host().write_bytes(&temporary, &bytes) {
        return Err(host_error(vm, "atomic_write_bytes", &error));
    }
    if let Err(error) = vm.host().rename(&temporary, &path) {
        let _ = vm.host().remove_file(&temporary);
        return Err(host_error(vm, "atomic_write_bytes", &error));
    }
    Ok(Value::Null)
}

#[cfg(not(target_arch = "wasm32"))]
fn terminal_dimensions() -> (usize, usize) {
    terminal_size::terminal_size()
        .map(|(width, height)| (width.0 as usize, height.0 as usize))
        .unwrap_or((80, 24))
}

#[cfg(target_arch = "wasm32")]
fn terminal_dimensions() -> (usize, usize) {
    (80, 24)
}

pub fn terminal_width(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let _ = vm;
    Ok(Value::Int(terminal_dimensions().0 as i64))
}

pub fn terminal_height(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let _ = vm;
    Ok(Value::Int(terminal_dimensions().1 as i64))
}

pub fn terminal_size(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let (width, height) = terminal_dimensions();
    let entries = vec![
        (
            vm.alloc_string("width".to_string()),
            Value::Int(width as i64),
        ),
        (
            vm.alloc_string("height".to_string()),
            Value::Int(height as i64),
        ),
    ];
    Ok(vm.alloc_object_value(Object::Dict(entries.into())))
}
