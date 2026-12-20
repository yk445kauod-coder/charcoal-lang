//! Type-tagged serialization for Cortex values.

use std::collections::HashMap;

use cortex_vm::value::InstanceValue;
use cortex_vm::{DictValue, ObjId, Object, RuntimeError, Value, Vm};
use serde_json::{Value as Json, json};

use crate::text_arg;

const MAX_TEXT_BYTES: usize = 64 * 1024 * 1024;
const MAX_DEPTH: usize = 512;

fn error(vm: &Vm, message: impl Into<String>) -> RuntimeError {
    vm.runtime_error("CTX302", message.into(), "تعذر تحويل القيمة")
}

fn encode(
    vm: &Vm,
    value: Value,
    seen: &mut HashMap<ObjId, usize>,
    next_id: &mut usize,
    depth: usize,
) -> Result<Json, String> {
    if depth > MAX_DEPTH {
        return Err("value is too deeply nested to serialize".to_string());
    }
    Ok(match value {
        Value::Null => json!({"$": "null"}),
        Value::Bool(value) => json!({"$": "bool", "v": value}),
        Value::Int(value) => json!({"$": "int", "v": value}),
        Value::Float(value) => {
            if value.is_finite() {
                json!({"$": "float", "v": value})
            } else {
                let text = if value.is_nan() {
                    "nan"
                } else if value.is_sign_negative() {
                    "-inf"
                } else {
                    "inf"
                };
                json!({"$": "float", "v": text})
            }
        }
        Value::Obj(id) => match vm.heap_get(id) {
            Object::Str(text) => json!({"$": "str", "v": text}),
            Object::List(items) => {
                if let Some(existing) = seen.get(&id) {
                    return Ok(json!({"$": "ref", "id": existing}));
                }
                let number = *next_id;
                *next_id += 1;
                seen.insert(id, number);
                let items = items
                    .iter()
                    .map(|item| encode(vm, *item, seen, next_id, depth + 1))
                    .collect::<Result<Vec<_>, _>>()?;
                json!({"$": "list", "id": number, "v": items})
            }
            Object::Dict(entries) => {
                if let Some(existing) = seen.get(&id) {
                    return Ok(json!({"$": "ref", "id": existing}));
                }
                let number = *next_id;
                *next_id += 1;
                seen.insert(id, number);
                let entries = entries
                    .iter()
                    .map(|(key, value)| {
                        Ok(json!([
                            encode(vm, *key, seen, next_id, depth + 1)?,
                            encode(vm, *value, seen, next_id, depth + 1)?
                        ]))
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                json!({"$": "dict", "id": number, "v": entries})
            }
            Object::Set(entries) => {
                if let Some(existing) = seen.get(&id) {
                    return Ok(json!({"$": "ref", "id": existing}));
                }
                let number = *next_id;
                *next_id += 1;
                seen.insert(id, number);
                let items = entries
                    .iter()
                    .map(|(key, _)| encode(vm, *key, seen, next_id, depth + 1))
                    .collect::<Result<Vec<_>, _>>()?;
                json!({"$": "set", "id": number, "v": items})
            }
            Object::Instance(instance) => {
                if let Some(existing) = seen.get(&id) {
                    return Ok(json!({"$": "ref", "id": existing}));
                }
                let class = match vm.heap_get(instance.class) {
                    Object::Class(class) => class.name.clone(),
                    _ => return Err("instance has no class".to_string()),
                };
                let number = *next_id;
                *next_id += 1;
                seen.insert(id, number);
                let fields = instance
                    .fields
                    .iter()
                    .map(|(name, value)| {
                        Ok(json!([name, encode(vm, *value, seen, next_id, depth + 1)?]))
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                json!({"$": "instance", "id": number, "class": class, "fields": fields})
            }
            other => {
                return Err(format!(
                    "cannot serialize {}",
                    match other {
                        Object::Function(_) => "a function",
                        Object::Closure(_) => "a closure",
                        Object::Cell(_) => "a cell",
                        Object::Class(_) => "a class",
                        Object::BoundMethod(_) => "a bound method",
                        Object::UnboundMethod(_) => "an unbound method",
                        Object::Future(_) => "a future",
                        Object::Native(_) => "a native value",
                        _ => "this value",
                    }
                ));
            }
        },
    })
}

fn register(refs: &mut Vec<Option<Value>>, id: Option<usize>, value: Value) -> Result<(), String> {
    let Some(id) = id else {
        return Ok(());
    };
    if id < refs.len() {
        if refs[id].is_some() {
            return Err(format!("duplicate object id {id}"));
        }
        refs[id] = Some(value);
    } else if id == refs.len() {
        refs.push(Some(value));
    } else {
        return Err(format!("object id {id} is out of order"));
    }
    Ok(())
}

fn field<'a>(value: &'a Json, name: &str) -> Result<&'a Json, String> {
    value
        .get(name)
        .ok_or_else(|| format!("serialized value is missing '{name}'"))
}

fn string_field(value: &Json, name: &str) -> Result<String, String> {
    field(value, name)?
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("serialized '{name}' is not a string"))
}

fn array_field<'a>(value: &'a Json, name: &str) -> Result<&'a Vec<Json>, String> {
    field(value, name)?
        .as_array()
        .ok_or_else(|| format!("serialized '{name}' is not a list"))
}

fn object_id(value: &Json) -> Result<Option<usize>, String> {
    match value.get("id") {
        Some(Json::Number(number)) => number
            .as_u64()
            .map(|id| Some(id as usize))
            .ok_or_else(|| "serialized id is not a non-negative integer".to_string()),
        None => Ok(None),
        _ => Err("serialized id is not an integer".to_string()),
    }
}

fn decode(
    vm: &mut Vm,
    value: &Json,
    refs: &mut Vec<Option<Value>>,
    depth: usize,
) -> Result<Value, String> {
    if depth > MAX_DEPTH {
        return Err("serialized value is too deeply nested".to_string());
    }
    let tag = value
        .get("$")
        .and_then(Json::as_str)
        .ok_or_else(|| "serialized value has no type tag".to_string())?;
    match tag {
        "null" => Ok(Value::Null),
        "bool" => field(value, "v")?
            .as_bool()
            .map(Value::Bool)
            .ok_or_else(|| "serialized bool is invalid".to_string()),
        "int" => field(value, "v")?
            .as_i64()
            .map(Value::Int)
            .ok_or_else(|| "serialized int is invalid".to_string()),
        "float" => match field(value, "v")? {
            Json::Number(number) => number
                .as_f64()
                .map(Value::Float)
                .ok_or_else(|| "serialized float is invalid".to_string()),
            Json::String(text) => match text.as_str() {
                "nan" => Ok(Value::Float(f64::NAN)),
                "inf" => Ok(Value::Float(f64::INFINITY)),
                "-inf" => Ok(Value::Float(f64::NEG_INFINITY)),
                _ => Err("serialized float is invalid".to_string()),
            },
            _ => Err("serialized float is invalid".to_string()),
        },
        "str" => string_field(value, "v").map(|text| vm.alloc_string(text)),
        "ref" => {
            let id = object_id(value)?.ok_or_else(|| "ref has no id".to_string())?;
            refs.get(id)
                .and_then(|value| *value)
                .ok_or_else(|| format!("ref points at unknown id {id}"))
        }
        "list" => {
            let placeholder = vm.alloc_object_value(Object::List(Vec::new()));
            let Value::Obj(id) = placeholder else {
                unreachable!("alloc returns an object")
            };
            register(refs, object_id(value)?, placeholder)?;
            let items = array_field(value, "v")?
                .iter()
                .map(|item| decode(vm, item, refs, depth + 1))
                .collect::<Result<Vec<_>, _>>()?;
            *vm.heap_get_mut(id) = Object::List(items);
            Ok(placeholder)
        }
        "dict" => {
            let placeholder = vm.alloc_object_value(Object::Dict(DictValue::new(Vec::new())));
            let Value::Obj(id) = placeholder else {
                unreachable!("alloc returns an object")
            };
            register(refs, object_id(value)?, placeholder)?;
            let entries = array_field(value, "v")?
                .iter()
                .map(|entry| {
                    let pair = entry
                        .as_array()
                        .filter(|pair| pair.len() == 2)
                        .ok_or_else(|| "dict entry is not a [key, value] pair".to_string())?;
                    Ok((
                        decode(vm, &pair[0], refs, depth + 1)?,
                        decode(vm, &pair[1], refs, depth + 1)?,
                    ))
                })
                .collect::<Result<Vec<_>, String>>()?;
            *vm.heap_get_mut(id) = Object::Dict(DictValue::new(entries));
            Ok(placeholder)
        }
        "set" => {
            let placeholder = vm.alloc_object_value(Object::Set(DictValue::new(Vec::new())));
            let Value::Obj(id) = placeholder else {
                unreachable!("alloc returns an object")
            };
            register(refs, object_id(value)?, placeholder)?;
            let mut set = DictValue::new(Vec::new());
            for item in array_field(value, "v")? {
                let key = decode(vm, item, refs, depth + 1)?;
                set.insert(
                    key,
                    Value::Bool(true),
                    |key| vm.hash_key(key),
                    |left, right| vm.keys_equal(left, right),
                );
            }
            *vm.heap_get_mut(id) = Object::Set(set);
            Ok(placeholder)
        }
        "instance" => {
            let class_name = string_field(value, "class")?;
            let class = vm
                .global_value(&class_name)
                .ok_or_else(|| format!("class '{class_name}' is not defined"))?;
            let Value::Obj(class_id) = class else {
                return Err(format!("'{class_name}' is not a class"));
            };
            if !matches!(vm.heap_get(class_id), Object::Class(_)) {
                return Err(format!("'{class_name}' is not a class"));
            }
            let placeholder = vm.alloc_object_value(Object::Instance(InstanceValue {
                class: class_id,
                fields: Vec::new(),
            }));
            let Value::Obj(id) = placeholder else {
                unreachable!("alloc returns an object")
            };
            register(refs, object_id(value)?, placeholder)?;
            let fields = array_field(value, "fields")?
                .iter()
                .map(|entry| {
                    let pair = entry
                        .as_array()
                        .filter(|pair| pair.len() == 2)
                        .ok_or_else(|| "instance field is not a [name, value] pair".to_string())?;
                    let name = pair[0]
                        .as_str()
                        .ok_or_else(|| "instance field name is not a string".to_string())?;
                    Ok((name.to_string(), decode(vm, &pair[1], refs, depth + 1)?))
                })
                .collect::<Result<Vec<_>, String>>()?;
            *vm.heap_get_mut(id) = Object::Instance(InstanceValue {
                class: class_id,
                fields,
            });
            Ok(placeholder)
        }
        other => Err(format!("unknown serialized type tag '{other}'")),
    }
}

/// `serialize(value)` returns a type-tagged JSON string that preserves
/// dictionaries with non-string keys, sets, class instances and cycles.
pub fn serialize(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = *args
        .first()
        .ok_or_else(|| error(vm, "serialize expects a value"))?;
    let mut seen = HashMap::new();
    let mut next_id = 0;
    let encoded =
        encode(vm, value, &mut seen, &mut next_id, 0).map_err(|message| error(vm, message))?;
    let text = serde_json::to_string(&encoded)
        .map_err(|problem| error(vm, format!("serialize failed: {problem}")))?;
    Ok(vm.alloc_string(text))
}

/// `deserialize(text)` rebuilds a value produced by `serialize`.
pub fn deserialize(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "deserialize")?;
    if text.len() > MAX_TEXT_BYTES {
        return Err(error(vm, "serialized text exceeds the 64 MiB limit"));
    }
    let parsed: Json = serde_json::from_str(&text)
        .map_err(|problem| error(vm, format!("deserialize failed: {problem}")))?;
    let mut refs = Vec::new();
    decode(vm, &parsed, &mut refs, 0).map_err(|message| error(vm, message))
}
