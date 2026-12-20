//! RFC 4180 CSV parsing and writing.
//!
//! `csv_parse(text[, header])` returns a list of rows (or a list of dicts
//! keyed by the first row). `csv_stringify(rows[, header])` is the inverse.

use cortex_vm::{DictValue, Object, RuntimeError, Value, Vm};

use crate::collections::{list_arg, text_value};
use crate::{text_arg, type_error};

fn header_arg(vm: &Vm, args: &[Value], name: &str) -> Result<bool, RuntimeError> {
    match args.get(1) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(value)) => Ok(*value),
        Some(_) => Err(type_error(vm, &format!("{name} expects a boolean"))),
    }
}

fn parse_rows(text: &str) -> Result<Vec<Vec<String>>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut after_quote = false;
    let mut field_touched = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                    after_quote = true;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        if after_quote {
            match ch {
                ',' => {
                    row.push(std::mem::take(&mut field));
                    after_quote = false;
                    field_touched = false;
                }
                '\r' | '\n' => {
                    if ch == '\r' && chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                    after_quote = false;
                    field_touched = false;
                }
                _ => return Err("unexpected text after a closing quote".into()),
            }
            continue;
        }
        match ch {
            '"' if !field_touched && field.is_empty() => {
                in_quotes = true;
                field_touched = true;
            }
            '"' => return Err("unexpected quote in an unquoted field".into()),
            ',' => {
                row.push(std::mem::take(&mut field));
                field_touched = false;
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                field_touched = false;
            }
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                field_touched = false;
            }
            _ => {
                field.push(ch);
                field_touched = true;
            }
        }
    }
    if in_quotes {
        return Err("unterminated quoted field".into());
    }
    if field_touched || !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}

fn string_value(vm: &mut Vm, text: String) -> Value {
    vm.alloc_string(text)
}

fn list_value(vm: &mut Vm, items: Vec<Value>) -> Value {
    vm.alloc_object_value(Object::List(items))
}

fn dict_value(vm: &mut Vm, entries: Vec<(String, String)>) -> Value {
    let entries = entries
        .into_iter()
        .map(|(key, value)| (string_value(vm, key), string_value(vm, value)))
        .collect();
    vm.alloc_object_value(Object::Dict(DictValue::new(entries)))
}

pub fn parse(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "csv_parse")?;
    let header = header_arg(vm, args, "csv_parse")?;
    let mut rows = parse_rows(&text).map_err(|error| {
        vm.runtime_error(
            "CTX302",
            format!("csv_parse: {error}"),
            "csv_parse: نص CSV غير صالح",
        )
    })?;
    if !header {
        let width = rows.first().map(Vec::len).unwrap_or(0);
        if let Some((index, row)) = rows.iter().enumerate().find(|(_, row)| row.len() != width) {
            return Err(vm.runtime_error(
                "CTX302",
                format!(
                    "csv_parse: row {} has {} fields but the first row has {width}",
                    index + 1,
                    row.len()
                ),
                format!(
                    "csv_parse: يحتوي الصف {} على {} حقول بينما يحتوي الصف الأول على {width}",
                    index + 1,
                    row.len()
                ),
            ));
        }
        let mut out = Vec::with_capacity(rows.len());
        for row in &mut rows {
            let fields = row.drain(..).map(|field| string_value(vm, field)).collect();
            out.push(list_value(vm, fields));
        }
        return Ok(list_value(vm, out));
    }
    let Some(headers) = rows.first().cloned() else {
        return Ok(list_value(vm, Vec::new()));
    };
    for (index, name) in headers.iter().enumerate() {
        if headers[..index].contains(name) {
            return Err(vm.runtime_error(
                "CTX302",
                format!("csv_parse: duplicate header '{name}'"),
                format!("csv_parse: عنوان مكرر '{name}'"),
            ));
        }
    }
    let mut out = Vec::with_capacity(rows.len().saturating_sub(1));
    for (index, row) in rows.drain(1..).enumerate() {
        if row.len() > headers.len() {
            return Err(vm.runtime_error(
                "CTX302",
                format!(
                    "csv_parse: row {} has {} fields but the header has {}",
                    index + 2,
                    row.len(),
                    headers.len()
                ),
                format!(
                    "csv_parse: يحتوي الصف {} على {} حقول بينما يحتوي العنوان على {}",
                    index + 2,
                    row.len(),
                    headers.len()
                ),
            ));
        }
        let entries = headers
            .iter()
            .enumerate()
            .map(|(index, key)| (key.clone(), row.get(index).cloned().unwrap_or_default()))
            .collect();
        out.push(dict_value(vm, entries));
    }
    Ok(list_value(vm, out))
}

fn escape_field(field: &str) -> String {
    if field.is_empty() {
        return "\"\"".to_string();
    }
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

fn row_fields(vm: &Vm, value: Value, name: &str) -> Result<Vec<String>, RuntimeError> {
    let Value::Obj(id) = value else {
        return Err(type_error(vm, &format!("{name} expects a list of rows")));
    };
    match vm.heap_get(id) {
        Object::List(items) => {
            let mut fields = Vec::with_capacity(items.len());
            for item in items {
                let text = match item {
                    Value::Null => String::new(),
                    Value::Int(value) => value.to_string(),
                    Value::Float(value) => value.to_string(),
                    Value::Bool(value) => value.to_string(),
                    _ => text_value(vm, *item).ok_or_else(|| {
                        type_error(vm, &format!("{name} expects text, numbers or booleans"))
                    })?,
                };
                fields.push(text);
            }
            Ok(fields)
        }
        _ => Err(type_error(vm, &format!("{name} expects a list of rows"))),
    }
}

fn dict_row(
    vm: &Vm,
    value: Value,
    headers: &[String],
    name: &str,
) -> Result<Vec<String>, RuntimeError> {
    let Value::Obj(id) = value else {
        return Err(type_error(vm, &format!("{name} expects a list of dicts")));
    };
    let Object::Dict(entries) = vm.heap_get(id) else {
        return Err(type_error(vm, &format!("{name} expects a list of dicts")));
    };
    if entries.len() != headers.len() {
        return Err(vm.runtime_error(
            "CTX302",
            format!(
                "{name}: row has {} fields but the header has {}",
                entries.len(),
                headers.len()
            ),
            format!(
                "{name}: يحتوي الصف على {} حقول بينما يحتوي العنوان على {}",
                entries.len(),
                headers.len()
            ),
        ));
    }
    let mut fields = Vec::with_capacity(headers.len());
    for header in headers {
        let found = entries.iter().find_map(|(key, value)| {
            (text_value(vm, *key).as_deref() == Some(header.as_str())).then_some(*value)
        });
        let Some(found) = found else {
            return Err(vm.runtime_error(
                "CTX302",
                format!("{name}: row is missing header '{header}'"),
                format!("{name}: الصف يفتقد العنوان '{header}'"),
            ));
        };
        let text = match found {
            Value::Null => String::new(),
            Value::Int(value) => value.to_string(),
            Value::Float(value) => value.to_string(),
            Value::Bool(value) => value.to_string(),
            _ => text_value(vm, found).ok_or_else(|| {
                type_error(vm, &format!("{name} expects text, numbers or booleans"))
            })?,
        };
        fields.push(text);
    }
    Ok(fields)
}

pub fn stringify(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let rows = list_arg(vm, args, 0, "csv_stringify")?;
    let header = header_arg(vm, args, "csv_stringify")?;
    let mut lines = Vec::with_capacity(rows.len() + 1);
    if header {
        let Some(first) = rows.first().copied() else {
            return Ok(string_value(vm, String::new()));
        };
        let Value::Obj(id) = first else {
            return Err(type_error(vm, "csv_stringify expects a list of dicts"));
        };
        let Object::Dict(entries) = vm.heap_get(id) else {
            return Err(type_error(vm, "csv_stringify expects a list of dicts"));
        };
        let headers: Vec<String> = entries
            .iter()
            .filter_map(|(key, _)| text_value(vm, *key))
            .collect();
        lines.push(
            headers
                .iter()
                .map(|h| escape_field(h))
                .collect::<Vec<_>>()
                .join(","),
        );
        for row in rows {
            let fields = dict_row(vm, row, &headers, "csv_stringify")?;
            lines.push(
                fields
                    .iter()
                    .map(|f| escape_field(f))
                    .collect::<Vec<_>>()
                    .join(","),
            );
        }
    } else {
        for row in rows {
            let fields = row_fields(vm, row, "csv_stringify")?;
            if fields.is_empty() {
                return Err(type_error(
                    vm,
                    "csv_stringify cannot represent a row with no fields",
                ));
            }
            lines.push(
                fields
                    .iter()
                    .map(|f| escape_field(f))
                    .collect::<Vec<_>>()
                    .join(","),
            );
        }
    }
    Ok(string_value(vm, lines.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::{escape_field, parse_rows};

    #[test]
    fn parses_quotes_newlines_and_ragged_rows() {
        let rows = parse_rows("a,b\r\n\"x,y\",\"he said \"\"hi\"\"\"\n\nc\n").unwrap();
        assert_eq!(
            rows,
            vec![
                vec!["a".to_string(), "b".to_string()],
                vec!["x,y".to_string(), "he said \"hi\"".to_string()],
                vec![String::new()],
                vec!["c".to_string()],
            ]
        );
    }

    #[test]
    fn strips_bom_and_handles_empty_input() {
        assert_eq!(parse_rows("").unwrap(), Vec::<Vec<String>>::new());
        assert_eq!(
            parse_rows("\u{feff}a\n").unwrap(),
            vec![vec!["a".to_string()]]
        );
    }

    #[test]
    fn escapes_only_when_needed() {
        assert_eq!(escape_field("plain"), "plain");
        assert_eq!(escape_field("a,b"), "\"a,b\"");
        assert_eq!(escape_field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(escape_field(""), "\"\"");
        assert_eq!(
            parse_rows(&escape_field("")).unwrap(),
            vec![vec![String::new()]]
        );
        assert!(parse_rows("\"a\"b").is_err());
        assert!(parse_rows("\"a").is_err());
        assert!(parse_rows("a\"b").is_err());
    }
}
