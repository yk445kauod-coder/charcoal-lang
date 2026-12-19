use cortex_vm::{DictValue, Object, RuntimeError, Value, Vm};

use crate::type_error;

fn text(vm: &Vm, value: Value, name: &str) -> Result<String, RuntimeError> {
    let Value::Obj(id) = value else {
        return Err(type_error(vm, &format!("{name} expects strings")));
    };
    match vm.heap_get(id) {
        Object::Str(text) => Ok(text.clone()),
        _ => Err(type_error(vm, &format!("{name} expects strings"))),
    }
}

fn coerce(vm: &mut Vm, text: &str, default: Value, name: &str) -> Result<Value, RuntimeError> {
    match default {
        Value::Bool(_) => match text.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Ok(Value::Bool(true)),
            "false" | "0" | "no" | "off" => Ok(Value::Bool(false)),
            _ => Err(type_error(
                vm,
                &format!("{name} expects a boolean for '{text}'"),
            )),
        },
        Value::Int(_) => text
            .parse::<i64>()
            .map(Value::Int)
            .map_err(|_| type_error(vm, &format!("{name} expects an integer for '{text}'"))),
        Value::Float(_) => text
            .parse::<f64>()
            .map(Value::Float)
            .map_err(|_| type_error(vm, &format!("{name} expects a number for '{text}'"))),
        _ => Ok(vm.alloc_string(text.to_string())),
    }
}

/// `parse_args(argv, spec)` parses `--name value`, `--name=value` and `-n value`
/// using the spec defaults for types. Unknown flags are an error.
pub fn parse_args(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let argv = crate::collections::list_arg(vm, args, 0, "parse_args")?;
    let Some(Value::Obj(spec_id)) = args.get(1).copied() else {
        return Err(type_error(vm, "parse_args expects a dict spec"));
    };
    let Object::Dict(spec) = vm.heap_get(spec_id).clone() else {
        return Err(type_error(vm, "parse_args expects a dict spec"));
    };
    let mut defaults = Vec::with_capacity(spec.len());
    for (key, value) in spec.iter() {
        let name = text(vm, *key, "parse_args spec keys")?;
        defaults.push((name, *value));
    }
    let mut values = defaults.clone();
    let mut positional = Vec::new();
    let mut help = false;
    let mut index = 0;
    while index < argv.len() {
        let argument = text(vm, argv[index], "parse_args arguments")?;
        index += 1;
        if argument == "--" {
            for rest in argv.iter().skip(index) {
                positional.push(*rest);
            }
            break;
        }
        if argument == "--help" || argument == "-h" {
            help = true;
            continue;
        }
        if let Some(long) = argument.strip_prefix("--") {
            let (flag, inline) = match long.split_once('=') {
                Some((flag, value)) => (flag, Some(value.to_string())),
                None => (long, None),
            };
            let normalized = flag.replace('-', "_");
            let negated = normalized.strip_prefix("no_").filter(|base| {
                defaults
                    .iter()
                    .any(|(name, value)| name == base && matches!(value, Value::Bool(_)))
            });
            let lookup = negated.unwrap_or(normalized.as_str());
            let Some((name, default)) = defaults
                .iter()
                .find(|(name, _)| name == lookup)
                .map(|(name, value)| (name.clone(), *value))
            else {
                let valid: Vec<&str> = defaults.iter().map(|(name, _)| name.as_str()).collect();
                return Err(type_error(
                    vm,
                    &format!(
                        "parse_args: unknown flag '--{flag}'; known flags: {}",
                        valid.join(", ")
                    ),
                ));
            };
            let value = if negated.is_some() {
                Value::Bool(false)
            } else if let Some(inline) = inline {
                coerce(vm, &inline, default, &name)?
            } else if matches!(default, Value::Bool(_)) {
                Value::Bool(true)
            } else if index < argv.len() {
                let next = text(vm, argv[index], "parse_args arguments")?;
                index += 1;
                coerce(vm, &next, default, &name)?
            } else {
                return Err(type_error(
                    vm,
                    &format!("parse_args: '--{flag}' needs a value"),
                ));
            };
            if let Some(slot) = values.iter_mut().find(|(key, _)| key == &name) {
                slot.1 = value;
            }
            continue;
        }
        if argument.starts_with('-') && argument.len() > 1 {
            let short = &argument[1..2];
            let matches: Vec<&(String, Value)> = defaults
                .iter()
                .filter(|(name, _)| name.starts_with(short))
                .collect();
            let Some((name, default)) = matches.first().map(|entry| (entry.0.clone(), entry.1))
            else {
                return Err(type_error(
                    vm,
                    &format!("parse_args: unknown flag '-{short}'"),
                ));
            };
            let value = if matches!(default, Value::Bool(_)) {
                Value::Bool(true)
            } else if index < argv.len() {
                let next = text(vm, argv[index], "parse_args arguments")?;
                index += 1;
                coerce(vm, &next, default, &name)?
            } else {
                return Err(type_error(
                    vm,
                    &format!("parse_args: '-{short}' needs a value"),
                ));
            };
            if let Some(slot) = values.iter_mut().find(|(key, _)| key == &name) {
                slot.1 = value;
            }
            continue;
        }
        positional.push(vm.alloc_string(argument));
    }
    values.push((
        "positional".to_string(),
        vm.alloc_object_value(Object::List(positional)),
    ));
    values.push(("help".to_string(), Value::Bool(help)));
    let entries = values
        .into_iter()
        .map(|(key, value)| (vm.alloc_string(key), value))
        .collect();
    Ok(vm.alloc_object_value(Object::Dict(DictValue::new(entries))))
}
