use cortex_vm::{Object, RuntimeError, Value, Vm};

use crate::{text_arg, type_error};

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn hex_encode(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "hex_encode")?;
    let mut output = String::with_capacity(text.len() * 2);
    for byte in text.as_bytes() {
        output.push_str(&format!("{byte:02x}"));
    }
    Ok(vm.alloc_string(output))
}

pub fn hex_decode(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "hex_decode")?;
    let text = text.trim();
    let chars: Vec<char> = text.chars().collect();
    if !chars.len().is_multiple_of(2) {
        return Err(type_error(
            vm,
            "hex_decode expects an even number of hex digits",
        ));
    }
    let mut bytes = Vec::with_capacity(chars.len() / 2);
    for pair in chars.chunks(2) {
        let high = pair[0].to_digit(16);
        let low = pair[1].to_digit(16);
        match (high, low) {
            (Some(high), Some(low)) => bytes.push((high * 16 + low) as u8),
            _ => return Err(type_error(vm, "hex_decode found an invalid hex digit")),
        }
    }
    String::from_utf8(bytes)
        .map(|text| vm.alloc_string(text))
        .map_err(|_| type_error(vm, "hex_decode produced invalid UTF-8"))
}

fn hex_bytes(text: &str) -> Result<Vec<u8>, String> {
    let text = text.trim();
    let chars: Vec<char> = text.chars().collect();
    if !chars.len().is_multiple_of(2) {
        return Err("expected an even number of hex digits".to_string());
    }
    let mut bytes = Vec::with_capacity(chars.len() / 2);
    for pair in chars.chunks(2) {
        let high = pair[0].to_digit(16);
        let low = pair[1].to_digit(16);
        match (high, low) {
            (Some(high), Some(low)) => bytes.push((high * 16 + low) as u8),
            _ => return Err("found an invalid hex digit".to_string()),
        }
    }
    Ok(bytes)
}

fn base64url(bytes: &[u8]) -> String {
    let mut output = String::new();
    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        output.push(BASE64[(first >> 2) as usize] as char);
        output.push(BASE64[(((first & 0x03) << 4) | (second >> 4)) as usize] as char);
        if chunk.len() > 1 {
            output.push(BASE64[(((second & 0x0f) << 2) | (third >> 6)) as usize] as char);
        }
        if chunk.len() > 2 {
            output.push(BASE64[(third & 0x3f) as usize] as char);
        }
    }
    output.replace('+', "-").replace('/', "_")
}

pub fn base64url_encode_hex(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "base64url_encode_hex")?;
    let bytes = hex_bytes(&text).map_err(|error| type_error(vm, &error))?;
    Ok(vm.alloc_string(base64url(&bytes)))
}

pub fn base64url_decode_hex(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "base64url_decode_hex")?;
    let normalized = text.trim().replace('-', "+").replace('_', "/");
    let padded = match normalized.len() % 4 {
        0 => normalized,
        2 => normalized + "==",
        3 => normalized + "=",
        _ => return Err(type_error(vm, "base64url_decode_hex has an invalid length")),
    };
    let clean: Vec<char> = padded.chars().filter(|ch| *ch != '=').collect();
    let mut bytes = Vec::new();
    for chunk in clean.chunks(4) {
        if chunk.len() == 1 {
            return Err(type_error(
                vm,
                "base64url_decode_hex expects complete groups of characters",
            ));
        }
        let mut values = [0u8; 4];
        for (index, ch) in chunk.iter().enumerate() {
            values[index] = base64_value(*ch)
                .ok_or_else(|| type_error(vm, "base64url_decode_hex found an invalid character"))?;
        }
        bytes.push((values[0] << 2) | (values[1] >> 4));
        if chunk.len() > 2 {
            bytes.push((values[1] << 4) | (values[2] >> 2));
        }
        if chunk.len() > 3 {
            bytes.push((values[2] << 6) | values[3]);
        }
    }
    Ok(vm.alloc_string(hex_string(&bytes)))
}

fn hex_string(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push_str(&format!("{byte:02x}"));
    }
    output
}

pub fn base64_encode(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "base64_encode")?;
    let bytes = text.as_bytes();
    let mut output = String::new();
    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        output.push(BASE64[(first >> 2) as usize] as char);
        output.push(BASE64[(((first & 0x03) << 4) | (second >> 4)) as usize] as char);
        output.push(if chunk.len() > 1 {
            BASE64[(((second & 0x0f) << 2) | (third >> 6)) as usize] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            BASE64[(third & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    Ok(vm.alloc_string(output))
}

fn base64_value(ch: char) -> Option<u8> {
    BASE64
        .iter()
        .position(|candidate| *candidate as char == ch)
        .map(|index| index as u8)
}

pub fn base64_decode(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "base64_decode")?;
    let clean: Vec<char> = text
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '=')
        .collect();
    let mut bytes = Vec::new();
    for chunk in clean.chunks(4) {
        if chunk.len() == 1 {
            return Err(type_error(
                vm,
                "base64_decode expects complete groups of characters",
            ));
        }
        let mut values = [0u8; 4];
        for (index, ch) in chunk.iter().enumerate() {
            values[index] = base64_value(*ch)
                .ok_or_else(|| type_error(vm, "base64_decode found an invalid character"))?;
        }
        bytes.push((values[0] << 2) | (values[1] >> 4));
        if chunk.len() > 2 {
            bytes.push((values[1] << 4) | (values[2] >> 2));
        }
        if chunk.len() > 3 {
            bytes.push((values[2] << 6) | values[3]);
        }
    }
    String::from_utf8(bytes)
        .map(|text| vm.alloc_string(text))
        .map_err(|_| type_error(vm, "base64_decode produced invalid UTF-8"))
}

fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte)
}

pub fn url_encode(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "url_encode")?;
    let mut output = String::new();
    for byte in text.as_bytes() {
        if is_unreserved(*byte) {
            output.push(*byte as char);
        } else {
            output.push_str(&format!("%{byte:02X}"));
        }
    }
    Ok(vm.alloc_string(output))
}

pub fn url_decode(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "url_decode")?;
    let bytes = text.as_bytes();
    let mut output = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return Err(type_error(vm, "url_decode found a truncated escape"));
            }
            let high = (bytes[index + 1] as char).to_digit(16);
            let low = (bytes[index + 2] as char).to_digit(16);
            match (high, low) {
                (Some(high), Some(low)) => output.push((high * 16 + low) as u8),
                _ => return Err(type_error(vm, "url_decode found an invalid escape")),
            }
            index += 3;
        } else if bytes[index] == b'+' {
            output.push(b' ');
            index += 1;
        } else {
            output.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(output)
        .map(|text| vm.alloc_string(text))
        .map_err(|_| type_error(vm, "url_decode produced invalid UTF-8"))
}

pub fn html_escape(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "html_escape")?;
    let mut output = String::new();
    for ch in text.chars() {
        match ch {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#39;"),
            _ => output.push(ch),
        }
    }
    Ok(vm.alloc_string(output))
}

pub fn html_unescape(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "html_unescape")?;
    Ok(vm.alloc_string(decode_html_entities(&text)))
}

fn decode_html_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find('&') {
        out.push_str(&rest[..index]);
        let after = &rest[index + 1..];
        let decoded = after
            .find(';')
            .and_then(|end| decode_entity(&after[..end]).map(|ch| (ch, end)));
        match decoded {
            Some((ch, end)) => {
                out.push(ch);
                rest = &after[end + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn decode_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => return Some('&'),
        "lt" => return Some('<'),
        "gt" => return Some('>'),
        "quot" => return Some('"'),
        "apos" => return Some('\''),
        "nbsp" => return Some('\u{00a0}'),
        _ => {}
    }
    let code = if let Some(hex) = entity
        .strip_prefix("#x")
        .or_else(|| entity.strip_prefix("#X"))
    {
        u32::from_str_radix(hex, 16).ok()?
    } else {
        entity.strip_prefix('#')?.parse::<u32>().ok()?
    };
    if code == 0 || code > 0x10FFFF {
        return None;
    }
    char::from_u32(code)
}

pub fn json_escape(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "json_escape")?;
    let encoded = serde_json::to_string(&text)
        .map_err(|error| type_error(vm, &format!("json_escape failed: {error}")))?;
    Ok(vm.alloc_string(encoded[1..encoded.len() - 1].to_string()))
}

pub fn json_unescape(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "json_unescape")?;
    let quoted = format!("\"{text}\"");
    let decoded: String = serde_json::from_str(&quoted)
        .map_err(|error| type_error(vm, &format!("json_unescape failed: {error}")))?;
    Ok(vm.alloc_string(decoded))
}

pub(crate) fn from_json(vm: &mut Vm, value: &serde_json::Value) -> Result<Value, RuntimeError> {
    Ok(match value {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(value) => Value::Bool(*value),
        serde_json::Value::Number(number) => {
            if let Some(value) = number.as_i64() {
                Value::Int(value)
            } else if let Some(value) = number.as_f64() {
                Value::Float(value)
            } else {
                return Err(type_error(vm, "unsupported JSON number"));
            }
        }
        serde_json::Value::String(text) => vm.alloc_string(text.clone()),
        serde_json::Value::Array(items) => {
            let mut values = Vec::with_capacity(items.len());
            for item in items {
                values.push(from_json(vm, item)?);
            }
            vm.alloc_object_value(Object::List(values))
        }
        serde_json::Value::Object(entries) => {
            let mut values = Vec::with_capacity(entries.len());
            for (key, value) in entries {
                let key = vm.alloc_string(key.clone());
                values.push((key, from_json(vm, value)?));
            }
            vm.alloc_object_value(Object::Dict(values.into()))
        }
    })
}

pub fn json_parse(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "json_parse")?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| type_error(vm, &format!("json_parse failed: {error}")))?;
    from_json(vm, &value)
}

pub(crate) fn to_json(vm: &Vm, value: Value) -> Result<serde_json::Value, RuntimeError> {
    to_json_depth(vm, value, 0)
}

fn to_json_depth(vm: &Vm, value: Value, depth: usize) -> Result<serde_json::Value, RuntimeError> {
    if depth > 64 {
        return Err(type_error(vm, "json_stringify nesting is too deep"));
    }
    Ok(match value {
        Value::Null => serde_json::Value::Null,
        Value::Bool(value) => serde_json::Value::Bool(value),
        Value::Int(value) => serde_json::Value::Number(value.into()),
        Value::Float(value) => serde_json::Number::from_f64(value)
            .map(serde_json::Value::Number)
            .ok_or_else(|| type_error(vm, "json_stringify cannot encode a non-finite float"))?,
        Value::Obj(id) => match vm.heap_get(id) {
            Object::Str(text) => serde_json::Value::String(text.clone()),
            Object::List(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(to_json_depth(vm, *item, depth + 1)?);
                }
                serde_json::Value::Array(values)
            }
            Object::Decimal(value) => serde_json::Number::from_f64(value.to_f64())
                .map(serde_json::Value::Number)
                .ok_or_else(|| {
                    type_error(vm, "json_stringify cannot encode a non-finite decimal")
                })?,
            Object::Dict(entries) => {
                let mut object = serde_json::Map::new();
                for (key, value) in entries {
                    object.insert(
                        vm.value_to_string(*key),
                        to_json_depth(vm, *value, depth + 1)?,
                    );
                }
                serde_json::Value::Object(object)
            }
            _ => {
                return Err(type_error(
                    vm,
                    "json_stringify cannot encode functions or classes",
                ));
            }
        },
    })
}

pub fn json_stringify(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = *args.first().ok_or_else(|| {
        vm.runtime_error(
            "CTX302",
            "json_stringify expects one argument",
            "متوقع وسيط واحد",
        )
    })?;
    let json = to_json(vm, value)?;
    let text = serde_json::to_string(&json)
        .map_err(|error| type_error(vm, &format!("json_stringify failed: {error}")))?;
    Ok(vm.alloc_string(text))
}
