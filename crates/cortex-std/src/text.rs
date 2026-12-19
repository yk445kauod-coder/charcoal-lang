use std::cell::RefCell;

use cortex_vm::{NativeValue, Object, RuntimeError, Value, Vm};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthChar;

use crate::{check_text_size, text_arg, type_error};

/// Terminal column width: East Asian wide/fullwidth characters and emoji take
/// two columns, combining marks take none, and ZWJ/VS16 clusters count once.
pub fn display_width_str(text: &str) -> usize {
    text.graphemes(true).map(grapheme_width).sum()
}

fn grapheme_width(grapheme: &str) -> usize {
    let chars: Vec<char> = grapheme.chars().collect();
    if chars.len() == 2 && chars.iter().all(|c| matches!(c, '\u{1F1E6}'..='\u{1F1FF}')) {
        return 2;
    }
    if grapheme.contains('\u{200D}') || grapheme.contains('\u{FE0F}') {
        return 2;
    }
    chars.iter().map(|c| c.width().unwrap_or(0)).sum::<usize>()
}

pub fn display_width(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "display_width")?;
    Ok(Value::Int(display_width_str(&text) as i64))
}

pub fn grapheme_count(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "grapheme_count")?;
    Ok(Value::Int(text.graphemes(true).count() as i64))
}

/// Strips a leading UTF-8 BOM and treats U+2028/U+2029 as line breaks.
pub fn normalize_text(text: &str) -> String {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    if text.contains('\u{2028}') || text.contains('\u{2029}') {
        text.replace(&['\u{2028}', '\u{2029}'][..], "\n")
    } else {
        text.to_string()
    }
}

const MAX_COLLECTION_ITEMS: usize = 1_000_000;

/// Mutable string accumulator. `text_builder_push` appends in place, so a
/// character-by-character loop stays linear instead of copying the prefix.
pub struct TextBuilder {
    text: RefCell<String>,
}

fn builder_arg<'a>(
    vm: &'a Vm,
    args: &[Value],
    index: usize,
    name: &str,
) -> Result<&'a TextBuilder, RuntimeError> {
    let Some(Value::Obj(id)) = args.get(index) else {
        return Err(type_error(vm, &format!("{name} expects a text builder")));
    };
    match vm.heap_get(*id) {
        Object::Native(native) => native
            .downcast_ref::<TextBuilder>()
            .ok_or_else(|| type_error(vm, &format!("{name} expects a text builder"))),
        _ => Err(type_error(vm, &format!("{name} expects a text builder"))),
    }
}

pub fn text_builder_new(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(vm.alloc_object_value(Object::Native(NativeValue::new(
        "text_builder",
        TextBuilder {
            text: RefCell::new(String::new()),
        },
    ))))
}

pub fn text_builder_push(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = match args.first() {
        Some(Value::Obj(id)) => *id,
        _ => {
            return Err(type_error(
                vm,
                "text_builder_push expects a text builder; use text_builder()",
            ));
        }
    };
    let text = text_arg(vm, args, 1, "text_builder_push")?;
    let builder = builder_arg(vm, args, 0, "text_builder_push")?;
    let mut buffer = builder.text.borrow_mut();
    let total = buffer
        .len()
        .checked_add(text.len())
        .filter(|length| *length <= crate::MAX_TEXT_BYTES)
        .ok_or_else(|| {
            vm.runtime_error(
                "CTX314",
                "text builder result is too large",
                "نتيجة منشئ النص كبيرة جدًا",
            )
        })?;
    let needed = total - buffer.len();
    buffer.reserve(needed);
    buffer.push_str(&text);
    Ok(Value::Obj(id))
}

pub fn text_builder_finish(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let builder = builder_arg(vm, args, 0, "text_builder_finish")?;
    let text = std::mem::take(&mut *builder.text.borrow_mut());
    text_result(vm, text, "text_builder_finish")
}

pub fn text_builder_len(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let builder = builder_arg(vm, args, 0, "text_builder_len")?;
    Ok(Value::Int(builder.text.borrow().len() as i64))
}

fn text_result(vm: &mut Vm, text: String, name: &str) -> Result<Value, RuntimeError> {
    check_text_size(vm, &text, name)?;
    Ok(vm.alloc_string(text))
}

fn push_checked(vm: &Vm, result: &mut String, text: &str, name: &str) -> Result<(), RuntimeError> {
    let total = result
        .len()
        .checked_add(text.len())
        .filter(|length| *length <= crate::MAX_TEXT_BYTES)
        .ok_or_else(|| {
            vm.runtime_error(
                "CTX314",
                format!("{name} result is too large"),
                "النتيجة كبيرة جدًا",
            )
        })?;
    result.reserve(total - result.len());
    result.push_str(text);
    Ok(())
}

fn int_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<i64, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value),
        _ => Err(type_error(vm, &format!("{name} expects an integer"))),
    }
}

pub fn upper(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "upper")?.to_uppercase();
    text_result(vm, text, "upper")
}

pub fn lower(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "lower")?.to_lowercase();
    text_result(vm, text, "lower")
}

pub fn trim(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(vm.alloc_string(text_arg(vm, args, 0, "trim")?.trim().to_string()))
}

pub fn trim_start(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(vm.alloc_string(
        text_arg(vm, args, 0, "trim_start")?
            .trim_start()
            .to_string(),
    ))
}

pub fn trim_right(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(vm.alloc_string(text_arg(vm, args, 0, "trim_right")?.trim_end().to_string()))
}

fn parsed_number(text: &str) -> Option<Value> {
    let normalized = crate::normalize_digits(text.trim());
    if normalized.is_empty() {
        return None;
    }
    if let Ok(value) = normalized.parse::<i64>() {
        return Some(Value::Int(value));
    }
    normalized.parse::<f64>().ok().map(Value::Float)
}

pub fn is_number(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "is_number")?;
    Ok(Value::Bool(parsed_number(&text).is_some()))
}

pub fn to_number(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "to_number")?;
    Ok(parsed_number(&text).unwrap_or(Value::Null))
}

pub fn starts_with(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "starts_with")?;
    let prefix = text_arg(vm, args, 1, "starts_with")?;
    Ok(Value::Bool(text.starts_with(&prefix)))
}

pub fn ends_with(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "ends_with")?;
    let suffix = text_arg(vm, args, 1, "ends_with")?;
    Ok(Value::Bool(text.ends_with(&suffix)))
}

pub fn repeat_text(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "repeat_text")?;
    let count = int_arg(vm, args, 1, "repeat_text")?;
    if !(0..=1_000_000).contains(&count) {
        return Err(vm.runtime_error(
            "CTX314",
            "repeat_text count must be between 0 and 1000000",
            "يجب أن يكون عدد تكرار repeat_text بين 0 و1000000",
        ));
    }
    let total = text
        .len()
        .checked_mul(count as usize)
        .filter(|length| *length <= 64 * 1024 * 1024)
        .ok_or_else(|| {
            vm.runtime_error(
                "CTX314",
                "repeat_text result is too large",
                "الناتج كبير جدًا",
            )
        })?;
    let mut result = String::with_capacity(total);
    for _ in 0..count {
        result.push_str(&text);
    }
    Ok(vm.alloc_string(result))
}

pub fn ord(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "ord")?;
    let Some(ch) = text.chars().next() else {
        return Err(type_error(vm, "ord expects a non-empty string"));
    };
    Ok(Value::Int(ch as i64))
}

pub fn chr(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let code = int_arg(vm, args, 0, "chr")?;
    let Some(ch) = u32::try_from(code).ok().and_then(char::from_u32) else {
        return Err(type_error(vm, "chr expects a valid Unicode code point"));
    };
    Ok(vm.alloc_string(ch.to_string()))
}

pub fn capitalize(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "capitalize")?;
    let mut chars = text.chars();
    let result = match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
        None => String::new(),
    };
    text_result(vm, result, "capitalize")
}

pub fn title(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "title")?;
    let mut result = String::with_capacity(text.len());
    let mut start_of_word = true;
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            if start_of_word {
                result.extend(ch.to_uppercase());
            } else {
                result.extend(ch.to_lowercase());
            }
            start_of_word = false;
        } else {
            result.push(ch);
            start_of_word = ch.is_whitespace() || ch == '-';
        }
    }
    text_result(vm, result, "title")
}

pub fn is_digit(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "is_digit")?;
    Ok(Value::Bool(
        !text.is_empty()
            && crate::normalize_digits(&text)
                .chars()
                .all(|ch| ch.is_ascii_digit()),
    ))
}

pub fn is_alpha(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "is_alpha")?;
    Ok(Value::Bool(
        !text.is_empty() && text.chars().all(char::is_alphabetic),
    ))
}

pub fn is_space(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "is_space")?;
    Ok(Value::Bool(
        !text.is_empty() && text.chars().all(char::is_whitespace),
    ))
}

pub fn strip_prefix(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "strip_prefix")?;
    let prefix = text_arg(vm, args, 1, "strip_prefix")?;
    Ok(vm.alloc_string(text.strip_prefix(&prefix).unwrap_or(&text).to_string()))
}

pub fn strip_suffix(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "strip_suffix")?;
    let suffix = text_arg(vm, args, 1, "strip_suffix")?;
    Ok(vm.alloc_string(text.strip_suffix(&suffix).unwrap_or(&text).to_string()))
}

fn fill_arg(vm: &Vm, args: &[Value]) -> Result<String, RuntimeError> {
    match args.get(2) {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::Str(fill) if !fill.is_empty() => Ok(fill.clone()),
            _ => Ok(" ".to_string()),
        },
        None => Ok(" ".to_string()),
        _ => Err(type_error(vm, "pad expects a string fill")),
    }
}

pub fn pad_left(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "pad_left")?;
    let width = int_arg(vm, args, 1, "pad_left")?.max(0) as usize;
    let fill = fill_arg(vm, args)?;
    let padding = width.saturating_sub(text.chars().count());
    let total = fill
        .len()
        .checked_mul(padding)
        .and_then(|length| length.checked_add(text.len()))
        .filter(|length| *length <= 64 * 1024 * 1024)
        .ok_or_else(|| type_error(vm, "pad_left result is too large"))?;
    let mut result = String::with_capacity(total);
    for _ in 0..padding {
        result.push_str(&fill);
    }
    result.push_str(&text);
    Ok(vm.alloc_string(result))
}

pub fn repeat(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "repeat")?;
    let count = int_arg(vm, args, 1, "repeat")?;
    if !(0..=1_000_000).contains(&count) {
        return Err(vm.runtime_error(
            "CTX314",
            "repeat count exceeds the 1000000 item limit",
            "عدد التكرار يتجاوز حد 1000000 عنصر",
        ));
    }
    let count = count as usize;
    let total = text
        .len()
        .checked_mul(count)
        .filter(|length| *length <= crate::MAX_TEXT_BYTES)
        .ok_or_else(|| {
            vm.runtime_error(
                "CTX314",
                "repeat exceeds the 64 MiB text limit",
                "الناتج يتجاوز حد 64 ميغابايت",
            )
        })?;
    let mut result = String::with_capacity(total);
    for _ in 0..count {
        result.push_str(&text);
    }
    text_result(vm, result, "repeat")
}

pub fn pad_right(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "pad_right")?;
    let width = int_arg(vm, args, 1, "pad_right")?.max(0) as usize;
    let fill = fill_arg(vm, args)?;
    let padding = width.saturating_sub(text.chars().count());
    let total = fill
        .len()
        .checked_mul(padding)
        .and_then(|length| length.checked_add(text.len()))
        .filter(|length| *length <= 64 * 1024 * 1024)
        .ok_or_else(|| type_error(vm, "pad_right result is too large"))?;
    let mut result = String::with_capacity(total);
    result.push_str(&text);
    for _ in 0..padding {
        result.push_str(&fill);
    }
    Ok(vm.alloc_string(result))
}

pub fn count_text(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "count_text")?;
    let needle = text_arg(vm, args, 1, "count_text")?;
    if needle.is_empty() {
        return Ok(Value::Int(0));
    }
    Ok(Value::Int(text.matches(&needle).count() as i64))
}

pub fn reverse_text(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(vm.alloc_string(
        text_arg(vm, args, 0, "reverse_text")?
            .chars()
            .rev()
            .collect(),
    ))
}

pub fn lines(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = normalize_text(&text_arg(vm, args, 0, "lines")?);
    let count = text.lines().count();
    if count > MAX_COLLECTION_ITEMS {
        return Err(vm.runtime_error(
            "CTX314",
            format!(
                "lines result is too large: {count} items exceeds the {MAX_COLLECTION_ITEMS} limit"
            ),
            "النتيجة تتجاوز حد 1000000 عنصر",
        ));
    }
    let items = text
        .lines()
        .map(|line| vm.alloc_string(line.to_string()))
        .collect();
    Ok(vm.alloc_object_value(Object::List(items)))
}

pub fn words(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "words")?;
    let count = text.split_whitespace().count();
    if count > MAX_COLLECTION_ITEMS {
        return Err(vm.runtime_error(
            "CTX314",
            format!(
                "words result is too large: {count} items exceeds the {MAX_COLLECTION_ITEMS} limit"
            ),
            "النتيجة تتجاوز حد 1000000 عنصر",
        ));
    }
    let items = text
        .split_whitespace()
        .map(|word| vm.alloc_string(word.to_string()))
        .collect();
    Ok(vm.alloc_object_value(Object::List(items)))
}

pub fn format(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let template = text_arg(vm, args, 0, "format")?;
    let values = match args.get(1) {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::List(items) => items.clone(),
            _ => return Err(type_error(vm, "format expects a list of values")),
        },
        _ => return Err(type_error(vm, "format expects a list of values")),
    };
    let mut index = 0;
    let mut result = String::new();
    let mut rest = template.as_str();
    while let Some(position) = rest.find("{}") {
        push_checked(vm, &mut result, &rest[..position], "format")?;
        if let Some(value) = values.get(index) {
            push_checked(vm, &mut result, &vm.value_to_string(*value), "format")?;
        } else {
            push_checked(vm, &mut result, "{}", "format")?;
        }
        index += 1;
        rest = &rest[position + 2..];
    }
    push_checked(vm, &mut result, rest, "format")?;
    Ok(vm.alloc_string(result))
}

fn words_of(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for part in text
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|part| !part.is_empty())
    {
        let chars: Vec<char> = part.chars().collect();
        let mut start = 0;
        for index in 1..chars.len() {
            let previous = chars[index - 1];
            let current = chars[index];
            let next = chars.get(index + 1).copied();
            let boundary = current.is_uppercase()
                && (previous.is_lowercase()
                    || previous.is_ascii_digit()
                    || (previous.is_uppercase()
                        && next.map(|n| n.is_lowercase()).unwrap_or(false)));
            if boundary {
                words.push(
                    chars[start..index]
                        .iter()
                        .collect::<String>()
                        .to_lowercase(),
                );
                start = index;
            }
        }
        words.push(chars[start..].iter().collect::<String>().to_lowercase());
    }
    words
}

pub fn camel(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "camel")?;
    let parts = words_of(&text);
    let result = parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            if index == 0 {
                part.clone()
            } else {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            }
        })
        .collect::<String>();
    text_result(vm, result, "camel")
}

pub fn snake(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "snake")?;
    text_result(vm, words_of(&text).join("_"), "snake")
}

pub fn kebab(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "kebab")?;
    text_result(vm, words_of(&text).join("-"), "kebab")
}

pub fn slug(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "slug")?;
    let slug = words_of(&text).join("-");
    text_result(vm, slug.trim_matches('-').to_string(), "slug")
}

pub fn char_code_at(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "char_code_at")?;
    let index = int_arg(vm, args, 1, "char_code_at")?;
    if index < 0 {
        return Err(vm.runtime_error(
            "CTX304",
            format!("char_code_at index out of range: {index}"),
            format!("فهرس char_code_at خارج النطاق: {index}"),
        ));
    }
    let Some(ch) = text.chars().nth(index as usize) else {
        return Err(vm.runtime_error(
            "CTX304",
            format!(
                "char_code_at index out of range: {index} (length {})",
                text.chars().count()
            ),
            format!(
                "فهرس char_code_at خارج النطاق: {index} (الطول {})",
                text.chars().count()
            ),
        ));
    };
    Ok(Value::Int(ch as i64))
}

pub fn code_point_count(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "code_point_count")?;
    Ok(Value::Int(text.chars().count() as i64))
}

pub fn char_at(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "char_at")?;
    let index = int_arg(vm, args, 1, "char_at")?;
    if index < 0 {
        return Err(vm.runtime_error(
            "CTX304",
            format!("char_at index out of range: {index}"),
            format!("فهرس char_at خارج النطاق: {index}"),
        ));
    }
    match text.chars().nth(index as usize) {
        Some(ch) => Ok(vm.alloc_string(ch.to_string())),
        None => Err(vm.runtime_error(
            "CTX304",
            format!(
                "char_at index out of range: {index} (length {})",
                text.chars().count()
            ),
            format!(
                "فهرس char_at خارج النطاق: {index} (الطول {})",
                text.chars().count()
            ),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::display_width_str;
    use unicode_segmentation::UnicodeSegmentation;

    #[test]
    fn display_width_handles_wide_and_combining_text() {
        assert_eq!(display_width_str("hello"), 5);
        assert_eq!(display_width_str("🐄"), 2);
        assert_eq!(display_width_str("漢字"), 4);
        assert_eq!(display_width_str("e\u{301}"), 1);
        assert_eq!(display_width_str("👨‍👩‍👧‍👦"), 2);
        assert_eq!(display_width_str("🇪🇬"), 2);
        assert_eq!(display_width_str("❤️"), 2);
        assert_eq!(display_width_str("مرحبا Cortex 🐄 漢字"), 20);
    }

    #[test]
    fn grapheme_count_counts_clusters() {
        assert_eq!("👨‍👩‍👧‍👦".graphemes(true).count(), 1);
        assert_eq!("مرحبا Cortex 🐄 漢字".graphemes(true).count(), 17);
    }
}
