use std::time::Instant;

use cortex_vm::{DictValue, Object, RuntimeError, Value, Vm};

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

/// `is_tty()` reports whether stdin is an interactive terminal.
pub fn is_tty(_vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::io::IsTerminal;
        Ok(Value::Bool(std::io::stdin().is_terminal()))
    }
    #[cfg(target_arch = "wasm32")]
    {
        Ok(Value::Bool(false))
    }
}

/// `raw_mode(enabled)` switches stdin between line and raw (no echo, no
/// line buffering, no signal keys) mode. Programs must restore it with
/// `raw_mode(false)` before exiting.
pub fn raw_mode(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let enabled = match one(vm, args)? {
        Value::Bool(value) => *value,
        Value::Int(value) => *value != 0,
        _ => return Err(type_error(vm, "raw_mode expects a boolean")),
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::io::IsTerminal;
        if enabled && !std::io::stdin().is_terminal() {
            return Err(vm.runtime_error(
                "CTX302",
                "raw_mode requires an interactive stdin",
                "الوضع الخام يتطلب مدخلًا تفاعليًا",
            ));
        }
        let result = if enabled {
            crossterm::terminal::enable_raw_mode()
        } else {
            crossterm::terminal::disable_raw_mode()
        };
        result.map_err(|error| host_error(vm, "raw_mode", &error.to_string()))?;
        Ok(Value::Null)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = enabled;
        Err(vm.runtime_error(
            "CTX302",
            "raw_mode is not available in the browser",
            "الوضع الخام غير متاح في المتصفح",
        ))
    }
}

/// `read_key([timeout_ms])` returns one key name, or `null` when the timeout
/// expires. `0` polls without waiting. Requires `raw_mode(true)` for
/// single-key input without Enter.
pub fn read_key(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let timeout = match args.first() {
        None => 0i64,
        Some(Value::Int(value)) => (*value).max(0),
        Some(_) => return Err(type_error(vm, "read_key timeout must be an integer")),
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::io::IsTerminal;
        // No terminal to poll (piped stdin, CI): there can never be a key.
        if !std::io::stdin().is_terminal() {
            return Ok(Value::Null);
        }
        let mut deadline =
            std::time::Instant::now() + std::time::Duration::from_millis(timeout as u64);
        if let Some(remaining) = vm.deadline_remaining() {
            if remaining.is_zero() {
                return Err(vm.timeout_error());
            }
            deadline = deadline.min(std::time::Instant::now() + remaining);
        }
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if !crossterm::event::poll(remaining)
                .map_err(|error| host_error(vm, "read_key", &error.to_string()))?
            {
                if vm.deadline_expired() {
                    return Err(vm.timeout_error());
                }
                return Ok(Value::Null);
            }
            let event = crossterm::event::read()
                .map_err(|error| host_error(vm, "read_key", &error.to_string()))?;
            if let crossterm::event::Event::Key(key) = event
                && key.kind != crossterm::event::KeyEventKind::Release
                && let Some(name) = key_name(key)
            {
                return Ok(vm.alloc_string(name));
            }
            if timeout == 0 {
                return Ok(Value::Null);
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = timeout;
        Err(vm.runtime_error(
            "CTX302",
            "read_key is not available in the browser",
            "قراءة المفاتيح غير متاحة في المتصفح",
        ))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn key_name(key: crossterm::event::KeyEvent) -> Option<String> {
    use crossterm::event::{KeyCode, KeyModifiers};
    let mut prefix = String::new();
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        prefix.push_str("ctrl-");
    }
    if key.modifiers.contains(KeyModifiers::ALT) {
        prefix.push_str("alt-");
    }
    let name = match key.code {
        KeyCode::Char(character) => {
            if prefix.is_empty() {
                character.to_string()
            } else {
                character.to_lowercase().to_string()
            }
        }
        KeyCode::Enter => "enter".to_string(),
        KeyCode::Esc => "esc".to_string(),
        KeyCode::Backspace => "backspace".to_string(),
        KeyCode::Tab => "tab".to_string(),
        KeyCode::BackTab => "backtab".to_string(),
        KeyCode::Delete => "delete".to_string(),
        KeyCode::Insert => "insert".to_string(),
        KeyCode::Home => "home".to_string(),
        KeyCode::End => "end".to_string(),
        KeyCode::PageUp => "pageup".to_string(),
        KeyCode::PageDown => "pagedown".to_string(),
        KeyCode::Up => "up".to_string(),
        KeyCode::Down => "down".to_string(),
        KeyCode::Left => "left".to_string(),
        KeyCode::Right => "right".to_string(),
        KeyCode::F(number) => format!("f{number}"),
        _ => return None,
    };
    Some(prefix + &name)
}

pub fn read_line(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let remaining = vm.deadline_remaining();
    if remaining.is_some_and(|left| left.is_zero()) {
        return Err(vm.timeout_error());
    }
    match vm.host().read_line_timeout("", remaining) {
        Ok(Some(line)) => Ok(vm.alloc_string(normalize_text(&line))),
        Ok(None) => Ok(Value::Null),
        Err(_) => Err(vm.timeout_error()),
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

/// `at_exit(callback)` runs `callback()` once after the program finishes,
/// including when it throws or receives SIGINT. Hooks run in reverse order.
pub fn at_exit(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let callback = *one(vm, args)?;
    if !vm.is_callable(callback) {
        return Err(type_error(vm, "at_exit expects a callable"));
    }
    vm.register_exit_hook(callback);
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
        crate::math::next_random(vm)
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
        crate::math::next_random(vm)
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

pub fn flush(_vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    Ok(Value::Null)
}

/// `save_floats(path, values)` writes a binary f64 checkpoint.
pub fn save_floats(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "save_floats")?;
    let values = crate::collections::list_arg(vm, args, 1, "save_floats")?;
    let mut bytes = Vec::with_capacity(12 + values.len() * 8);
    bytes.extend_from_slice(b"CXF1");
    bytes.extend_from_slice(&(values.len() as u64).to_le_bytes());
    for value in values {
        let number = match value {
            Value::Int(value) => value as f64,
            Value::Float(value) => value,
            _ => return Err(type_error(vm, "save_floats expects a list of numbers")),
        };
        bytes.extend_from_slice(&number.to_le_bytes());
    }
    let temporary = format!("{path}.tmp.{}", std::process::id());
    vm.host()
        .write_bytes(&temporary, &bytes)
        .map_err(|error| host_error(vm, "save_floats", &error))?;
    vm.host()
        .rename(&temporary, &path)
        .map_err(|error| host_error(vm, "save_floats", &error))?;
    Ok(Value::Null)
}

/// `load_floats(path)` reads a binary f64 checkpoint written by `save_floats`.
pub fn load_floats(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "load_floats")?;
    let bytes = vm
        .host()
        .read_bytes(&path)
        .map_err(|error| host_error(vm, "load_floats", &error))?;
    if bytes.len() < 12 || &bytes[..4] != b"CXF1" {
        return Err(checkpoint_error(
            vm,
            "load_floats: not a Cortex float checkpoint",
        ));
    }
    let mut length = [0u8; 8];
    length.copy_from_slice(&bytes[4..12]);
    let count = u64::from_le_bytes(length);
    let expected = usize::try_from(count)
        .ok()
        .and_then(|count| count.checked_mul(8))
        .and_then(|size| size.checked_add(12));
    if expected != Some(bytes.len()) {
        return Err(checkpoint_error(
            vm,
            "load_floats: checkpoint length does not match its header",
        ));
    }
    let values = bytes[12..]
        .as_chunks::<8>()
        .0
        .iter()
        .map(|chunk| Value::Float(f64::from_le_bytes(*chunk)))
        .collect();
    Ok(vm.alloc_object_value(Object::List(values)))
}

fn checkpoint_error(vm: &Vm, message: &str) -> RuntimeError {
    vm.runtime_error(
        "CTX311",
        message,
        "\u{062e}\u{0637}\u{0623} \u{0641}\u{064a} \u{0645}\u{0644}\u{0641} \u{0646}\u{0642}\u{0627}\u{0637} \u{0627}\u{0644}\u{062d}\u{0641}\u{0638}",
    )
}

/// `save_state(path, dict)` writes a binary checkpoint keyed by string names.
pub fn save_state(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "save_state")?;
    let Some(Value::Obj(id)) = args.get(1).copied() else {
        return Err(type_error(vm, "save_state expects a dict of number lists"));
    };
    let Object::Dict(dict) = vm.heap_get(id).clone() else {
        return Err(type_error(vm, "save_state expects a dict of number lists"));
    };
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"CXS1");
    bytes.extend_from_slice(&(dict.len() as u32).to_le_bytes());
    for (key, value) in dict.iter() {
        let Value::Obj(key_id) = key else {
            return Err(type_error(vm, "save_state keys must be strings"));
        };
        let Object::Str(name) = vm.heap_get(*key_id) else {
            return Err(type_error(vm, "save_state keys must be strings"));
        };
        bytes.extend_from_slice(&(name.len() as u32).to_le_bytes());
        bytes.extend_from_slice(name.as_bytes());
        let Value::Obj(list_id) = value else {
            return Err(type_error(vm, "save_state values must be lists of numbers"));
        };
        let Object::List(items) = vm.heap_get(*list_id).clone() else {
            return Err(type_error(vm, "save_state values must be lists of numbers"));
        };
        bytes.extend_from_slice(&(items.len() as u64).to_le_bytes());
        for item in items {
            let number = match item {
                Value::Int(value) => value as f64,
                Value::Float(value) => value,
                _ => return Err(type_error(vm, "save_state values must be lists of numbers")),
            };
            bytes.extend_from_slice(&number.to_le_bytes());
        }
    }
    let temporary = format!("{path}.tmp.{}", std::process::id());
    vm.host()
        .write_bytes(&temporary, &bytes)
        .map_err(|error| host_error(vm, "save_state", &error))?;
    vm.host()
        .rename(&temporary, &path)
        .map_err(|error| host_error(vm, "save_state", &error))?;
    Ok(Value::Null)
}

/// `load_state(path)` reads a keyed binary checkpoint written by `save_state`.
pub fn load_state(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    const MAX_ENTRIES: usize = 1_000_000;
    const MIN_ENTRY_BYTES: usize = 12;
    let path = text_arg(vm, args, 0, "load_state")?;
    let bytes = vm
        .host()
        .read_bytes(&path)
        .map_err(|error| host_error(vm, "load_state", &error))?;
    if bytes.len() < 8 || &bytes[..4] != b"CXS1" {
        return Err(checkpoint_error(
            vm,
            "load_state: not a Cortex state checkpoint",
        ));
    }
    let mut count_bytes = [0u8; 4];
    count_bytes.copy_from_slice(&bytes[4..8]);
    let count = u32::from_le_bytes(count_bytes) as usize;
    if count > MAX_ENTRIES {
        return Err(checkpoint_error(
            vm,
            "load_state: checkpoint has too many entries",
        ));
    }
    if count > bytes.len().saturating_sub(8) / MIN_ENTRY_BYTES {
        return Err(checkpoint_error(vm, "load_state: truncated entry"));
    }
    let mut cursor = 8;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let remaining = bytes.len().saturating_sub(cursor);
        if remaining < 4 {
            return Err(checkpoint_error(vm, "load_state: truncated key"));
        }
        let mut length = [0u8; 4];
        length.copy_from_slice(&bytes[cursor..cursor + 4]);
        cursor += 4;
        let key_len = u32::from_le_bytes(length) as usize;
        let key_end = cursor
            .checked_add(key_len)
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| checkpoint_error(vm, "load_state: truncated entry"))?;
        let key = String::from_utf8_lossy(&bytes[cursor..key_end]).into_owned();
        cursor = key_end;
        if bytes.len().saturating_sub(cursor) < 8 {
            return Err(checkpoint_error(vm, "load_state: truncated entry"));
        }
        let mut length = [0u8; 8];
        length.copy_from_slice(&bytes[cursor..cursor + 8]);
        cursor += 8;
        let value_len = u64::from_le_bytes(length);
        let value_bytes = usize::try_from(value_len)
            .ok()
            .and_then(|values| values.checked_mul(8))
            .ok_or_else(|| checkpoint_error(vm, "load_state: truncated values"))?;
        let values_end = cursor
            .checked_add(value_bytes)
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| checkpoint_error(vm, "load_state: truncated values"))?;
        let values = bytes[cursor..values_end]
            .as_chunks::<8>()
            .0
            .iter()
            .map(|chunk| Value::Float(f64::from_le_bytes(*chunk)))
            .collect();
        cursor = values_end;
        let key = vm.alloc_string(key);
        let values = vm.alloc_object_value(Object::List(values));
        entries.push((key, values));
    }
    Ok(vm.alloc_object_value(Object::Dict(DictValue::new(entries))))
}

static LOG_LEVEL: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);
static LOG_FILE: std::sync::OnceLock<std::sync::Mutex<Option<String>>> = std::sync::OnceLock::new();

fn log_file() -> &'static std::sync::Mutex<Option<String>> {
    LOG_FILE.get_or_init(|| std::sync::Mutex::new(None))
}

fn level_value(vm: &Vm, value: &Value, name: &str) -> Result<u8, RuntimeError> {
    match value {
        Value::Int(level) => Ok((*level).clamp(0, 3) as u8),
        Value::Obj(id) => match vm.heap_get(*id) {
            Object::Str(text) => match text.to_ascii_lowercase().as_str() {
                "debug" => Ok(0),
                "info" => Ok(1),
                "warn" | "warning" => Ok(2),
                "error" => Ok(3),
                _ => Err(type_error(
                    vm,
                    &format!("{name} expects debug, info, warn or error"),
                )),
            },
            _ => Err(type_error(vm, &format!("{name} expects a level name"))),
        },
        _ => Err(type_error(vm, &format!("{name} expects a level name"))),
    }
}

pub fn log_set_level(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = args
        .first()
        .ok_or_else(|| type_error(vm, "log_set_level expects a level"))?;
    let level = level_value(vm, value, "log_set_level")?;
    LOG_LEVEL.store(level, std::sync::atomic::Ordering::Relaxed);
    Ok(Value::Null)
}

pub fn log_to_file(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "log_to_file")?;
    let path = match cortex_vm::sandbox::root() {
        Some(root) => cortex_vm::sandbox::resolve_write(&root, &path)
            .map_err(|error| {
                vm.runtime_error(
                    "CTX311",
                    format!("log_to_file: {error}"),
                    "log_to_file: المسار خارج جذر العزل",
                )
            })?
            .display()
            .to_string(),
        None => path,
    };
    *log_file().lock().expect("log file lock") = Some(path);
    Ok(Value::Null)
}

fn emit_log(vm: &Vm, level: u8, message: &str) {
    if level < LOG_LEVEL.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let label = ["DEBUG", "INFO", "WARN", "ERROR"][level as usize];
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let stamp = chrono::DateTime::from_timestamp(seconds, 0)
        .map(|time| time.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_else(|| seconds.to_string());
    let line = format!("{stamp} {label} {message}");
    let path = log_file().lock().expect("log file lock").clone();
    if let Some(path) = path {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = writeln!(file, "{line}");
        }
    } else {
        eprintln!("{line}");
    }
    let _ = vm;
}

fn log_at(vm: &mut Vm, args: &[Value], level: u8, name: &str) -> Result<Value, RuntimeError> {
    let message = text_arg(vm, args, 0, name)?;
    emit_log(vm, level, &message);
    Ok(Value::Null)
}

pub fn log_debug(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    log_at(vm, args, 0, "log_debug")
}

pub fn log_info(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    log_at(vm, args, 1, "log_info")
}

pub fn log_warn(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    log_at(vm, args, 2, "log_warn")
}

pub fn log_error(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    log_at(vm, args, 3, "log_error")
}

pub fn cwd(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let path =
        std::env::current_dir().map_err(|error| host_error(vm, "cwd", &error.to_string()))?;
    Ok(vm.alloc_string(path.display().to_string()))
}

pub fn chdir(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "chdir")?;
    let path = match cortex_vm::sandbox::root() {
        Some(root) => cortex_vm::sandbox::resolve_read(&root, &path).map_err(|error| {
            vm.runtime_error(
                "CTX311",
                format!("chdir: {error}"),
                "chdir: المسار خارج جذر العزل",
            )
        })?,
        None => std::path::PathBuf::from(path),
    };
    std::env::set_current_dir(&path)
        .map_err(|error| host_error(vm, "chdir", &error.to_string()))?;
    Ok(Value::Null)
}

/// `run_process(program, args)` runs a program without a shell and returns its result.
const MAX_PROCESS_OUTPUT: usize = 16 * 1024 * 1024;

fn kill_process_group(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let _ = std::process::Command::new("kill")
            .args(["-KILL", &format!("-{}", child.id())])
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn read_capped(mut reader: impl std::io::Read) -> (Vec<u8>, bool) {
    let mut output = Vec::new();
    let mut truncated = false;
    let mut buffer = [0u8; 8192];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                let room = MAX_PROCESS_OUTPUT - output.len();
                output.extend_from_slice(&buffer[..count.min(room)]);
                if count > room {
                    truncated = true;
                    let _ = std::io::copy(&mut reader, &mut std::io::sink());
                    break;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    (output, truncated)
}

pub fn run_process(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    if cortex_vm::sandbox::root().is_some() {
        return Err(vm.runtime_error(
            "CTX311",
            "run_process is disabled by --sandbox",
            "run_process معطّل داخل العزل",
        ));
    }
    crate::check_deadline(vm)?;
    let program = text_arg(vm, args, 0, "run_process")?;
    let argv = crate::collections::list_arg(vm, args, 1, "run_process")?;
    let mut command = std::process::Command::new(&program);
    for value in argv {
        let Value::Obj(id) = value else {
            return Err(type_error(vm, "run_process arguments must be strings"));
        };
        let Object::Str(text) = vm.heap_get(id) else {
            return Err(type_error(vm, "run_process arguments must be strings"));
        };
        command.arg(text);
    }
    command.stdout(std::process::Stdio::piped());
    command.stderr(std::process::Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command
        .spawn()
        .map_err(|error| host_error(vm, "run_process", &error.to_string()))?;
    let stdout_reader = child.stdout.take().expect("stdout is piped");
    let stderr_reader = child.stderr.take().expect("stderr is piped");
    let stdout_thread = std::thread::spawn(move || read_capped(stdout_reader));
    let stderr_thread = std::thread::spawn(move || read_capped(stderr_reader));
    let deadline = vm.deadline_remaining().map(|left| Instant::now() + left);
    let status = loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|error| host_error(vm, "run_process", &error.to_string()))?
        {
            break status;
        }
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            kill_process_group(&mut child);
            return Err(vm.timeout_error());
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let mut stdout_thread = Some(stdout_thread);
    let mut stderr_thread = Some(stderr_thread);
    let mut stdout_result = None;
    let mut stderr_result = None;
    loop {
        if stdout_result.is_none()
            && stdout_thread
                .as_ref()
                .is_some_and(std::thread::JoinHandle::is_finished)
        {
            stdout_result = Some(stdout_thread.take().expect("stdout thread").join());
        }
        if stderr_result.is_none()
            && stderr_thread
                .as_ref()
                .is_some_and(std::thread::JoinHandle::is_finished)
        {
            stderr_result = Some(stderr_thread.take().expect("stderr thread").join());
        }
        if stdout_result.is_some() && stderr_result.is_some() {
            break;
        }
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            kill_process_group(&mut child);
            return Err(vm.timeout_error());
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let (stdout, stdout_truncated) = stdout_result.and_then(Result::ok).unwrap_or_default();
    let (stderr, stderr_truncated) = stderr_result.and_then(Result::ok).unwrap_or_default();
    let status = status.code().unwrap_or(-1);
    let mut stdout = String::from_utf8_lossy(&stdout).into_owned();
    let mut stderr = String::from_utf8_lossy(&stderr).into_owned();
    if stdout_truncated {
        stdout.push_str("\n[run_process: stdout truncated at 16 MiB]");
    }
    if stderr_truncated {
        stderr.push_str("\n[run_process: stderr truncated at 16 MiB]");
    }
    let entries = vec![
        ("status", Value::Int(i64::from(status))),
        ("stdout", vm.alloc_string(stdout)),
        ("stderr", vm.alloc_string(stderr)),
    ];
    let entries = entries
        .into_iter()
        .map(|(key, value)| (vm.alloc_string(key.to_string()), value))
        .collect();
    Ok(vm.alloc_object_value(Object::Dict(DictValue::new(entries))))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::key_name;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn key_names_cover_characters_and_special_keys() {
        assert_eq!(
            key_name(KeyEvent::new(KeyCode::Char('Q'), KeyModifiers::SHIFT)).as_deref(),
            Some("Q")
        );
        assert_eq!(
            key_name(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)).as_deref(),
            Some("ctrl-c")
        );
        assert_eq!(
            key_name(KeyEvent::new(KeyCode::F(12), KeyModifiers::NONE)).as_deref(),
            Some("f12")
        );
        assert_eq!(
            key_name(KeyEvent::new(KeyCode::Left, KeyModifiers::ALT)).as_deref(),
            Some("alt-left")
        );
        assert_eq!(
            key_name(KeyEvent::new(KeyCode::Null, KeyModifiers::NONE)),
            None
        );
    }
}
