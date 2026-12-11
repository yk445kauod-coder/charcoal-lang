#![forbid(unsafe_code)]

use charcoal_vm::{NativeFn, Object, RuntimeError, Value, Vm};

pub struct Stdlib;

impl Stdlib {
    pub fn install(vm: &mut Vm) {
        let natives: &[(&'static str, u8, NativeFn)] = &[
            ("len", 1, native_len),
            ("str", 1, native_str),
            ("int", 1, native_int),
            ("float", 1, native_float),
            ("bool", 1, native_bool),
            ("type", 1, native_type),
            ("abs", 1, native_abs),
            ("min", 2, native_min),
            ("max", 2, native_max),
            ("range", 2, native_range),
            ("print", 1, native_print),
            ("matches", 2, native_matches),
            ("find", 2, native_find),
            ("replace", 3, native_replace),
            ("assert", 1, native_assert),
            ("assert_eq", 2, native_assert_eq),
        ];
        for (name, arity, function) in natives {
            vm.register_native(name, *arity, *function);
        }
    }
}

fn type_error(vm: &Vm, message: &str) -> RuntimeError {
    vm.runtime_error("CHC302", message, "خطأ في نوع القيمة")
}

fn one<'a>(vm: &Vm, args: &'a [Value]) -> Result<&'a Value, RuntimeError> {
    args.first()
        .ok_or_else(|| vm.runtime_error("CHC302", "expected one argument", "متوقع وسيط واحد"))
}

fn native_len(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    match one(vm, args)? {
        Value::Obj(id) => match vm.heap_get(*id) {
            Object::Str(text) => Ok(Value::Int(text.chars().count() as i64)),
            Object::List(items) => Ok(Value::Int(items.len() as i64)),
            Object::Dict(entries) => Ok(Value::Int(entries.len() as i64)),
            _ => Err(type_error(vm, "len expects a string, list or dict")),
        },
        _ => Err(type_error(vm, "len expects a string, list or dict")),
    }
}

fn native_str(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = vm.value_to_string(*one(vm, args)?);
    Ok(vm.alloc_string(text))
}

fn native_int(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    match one(vm, args)? {
        Value::Int(value) => Ok(Value::Int(*value)),
        Value::Float(value) => Ok(Value::Int(*value as i64)),
        Value::Bool(value) => Ok(Value::Int(i64::from(*value))),
        Value::Obj(id) => match vm.heap_get(*id) {
            Object::Str(text) => text
                .trim()
                .parse::<i64>()
                .map(Value::Int)
                .map_err(|_| type_error(vm, "invalid integer string")),
            _ => Err(type_error(vm, "int expects a number or string")),
        },
        _ => Err(type_error(vm, "int expects a number or string")),
    }
}

fn native_float(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    match one(vm, args)? {
        Value::Int(value) => Ok(Value::Float(*value as f64)),
        Value::Float(value) => Ok(Value::Float(*value)),
        Value::Bool(value) => Ok(Value::Float(if *value { 1.0 } else { 0.0 })),
        Value::Obj(id) => match vm.heap_get(*id) {
            Object::Str(text) => text
                .trim()
                .parse::<f64>()
                .map(Value::Float)
                .map_err(|_| type_error(vm, "invalid float string")),
            _ => Err(type_error(vm, "float expects a number or string")),
        },
        _ => Err(type_error(vm, "float expects a number or string")),
    }
}

fn native_bool(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Bool(vm.is_truthy(*one(vm, args)?)))
}

fn native_type(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let name = vm.type_name(*one(vm, args)?);
    Ok(vm.alloc_string(name.to_string()))
}

fn native_abs(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    match one(vm, args)? {
        Value::Int(value) => value.checked_abs().map(Value::Int).ok_or_else(|| {
            vm.runtime_error("CHC301", "integer overflow", "تجاوز سعة العدد الصحيح")
        }),
        Value::Float(value) => Ok(Value::Float(value.abs())),
        _ => Err(type_error(vm, "abs expects a number")),
    }
}

fn native_min(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    min_max(vm, args, true)
}

fn native_max(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    min_max(vm, args, false)
}

fn min_max(vm: &Vm, args: &[Value], minimum: bool) -> Result<Value, RuntimeError> {
    let (Some(left), Some(right)) = (args.first(), args.get(1)) else {
        return Err(vm.runtime_error("CHC302", "expected two arguments", "متوقع وسيطان"));
    };
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => {
            let value = if minimum { *a.min(b) } else { *a.max(b) };
            Ok(Value::Int(value))
        }
        _ => {
            let (a, b) = numbers(vm, *left, *right)?;
            Ok(Value::Float(if minimum { a.min(b) } else { a.max(b) }))
        }
    }
}

fn native_range(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let (start, end) = match args {
        [Value::Int(start), Value::Int(end)] => (*start, *end),
        _ => return Err(type_error(vm, "range expects two integers")),
    };
    let count = end.saturating_sub(start);
    if count < 0 {
        return Ok(vm.alloc_object_value(Object::List(Vec::new())));
    }
    if count > 1_000_000 {
        return Err(vm.runtime_error("CHC301", "range is too large", "النطاق كبير جدًا"));
    }
    let items = (start..end).map(Value::Int).collect();
    Ok(vm.alloc_object_value(Object::List(items)))
}

fn native_print(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = vm.value_to_string(*one(vm, args)?);
    vm.write_output(&text);
    Ok(Value::Null)
}

fn text_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<String, RuntimeError> {
    match args.get(index) {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::Str(text) => Ok(text.clone()),
            _ => Err(type_error(vm, &format!("{name} expects strings"))),
        },
        _ => Err(type_error(vm, &format!("{name} expects strings"))),
    }
}

fn regex_arg(vm: &Vm, args: &[Value], index: usize) -> Result<regex::Regex, RuntimeError> {
    let pattern = text_arg(vm, args, index, "regex")?;
    regex::Regex::new(&pattern).map_err(|error| {
        let message = error.to_string();
        let detail = message
            .lines()
            .find_map(|line| line.trim().strip_prefix("error:").map(str::trim))
            .unwrap_or("invalid pattern");
        vm.runtime_error(
            "CHC305",
            format!("invalid regular expression: {detail}"),
            "تعبير نمطي غير صالح",
        )
    })
}

fn native_matches(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "matches")?;
    let pattern = regex_arg(vm, args, 1)?;
    Ok(Value::Bool(pattern.is_match(&text)))
}

fn native_find(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "find")?;
    let pattern = regex_arg(vm, args, 1)?;
    Ok(match pattern.find(&text) {
        Some(found) => vm.alloc_string(found.as_str().to_string()),
        None => Value::Null,
    })
}

fn native_replace(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "replace")?;
    let pattern = regex_arg(vm, args, 1)?;
    let replacement = text_arg(vm, args, 2, "replace")?;
    let result = pattern.replace_all(&text, replacement.as_str()).to_string();
    Ok(vm.alloc_string(result))
}

fn numbers(vm: &Vm, left: Value, right: Value) -> Result<(f64, f64), RuntimeError> {
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => Ok((a as f64, b as f64)),
        (Value::Int(a), Value::Float(b)) => Ok((a as f64, b)),
        (Value::Float(a), Value::Int(b)) => Ok((a, b as f64)),
        (Value::Float(a), Value::Float(b)) => Ok((a, b)),
        _ => Err(type_error(vm, "expected numbers")),
    }
}

fn native_assert(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    match args.first() {
        Some(Value::Bool(true)) => Ok(Value::Null),
        Some(Value::Bool(false)) => {
            Err(vm.runtime_error("CHC306", "assertion failed", "فشل التحقق"))
        }
        Some(_) => Err(type_error(vm, "assert expects a boolean")),
        None => Err(vm.runtime_error("CHC302", "assert expects one argument", "متوقع وسيط واحد")),
    }
}

fn native_assert_eq(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let Some(left) = args.first().copied() else {
        return Err(vm.runtime_error("CHC302", "assert_eq expects two arguments", "متوقع وسيطان"));
    };
    let Some(right) = args.get(1).copied() else {
        return Err(vm.runtime_error("CHC302", "assert_eq expects two arguments", "متوقع وسيطان"));
    };
    if vm.values_equal(left, right) {
        Ok(Value::Null)
    } else {
        let left_text = vm.value_to_string(left);
        let right_text = vm.value_to_string(right);
        Err(vm.runtime_error(
            "CHC306",
            format!("assertion failed: expected {right_text}, got {left_text}"),
            "فشل التحقق: القيم غير متساوية",
        ))
    }
}
