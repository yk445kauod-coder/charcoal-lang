use std::cmp::Ordering;

use cortex_vm::{DictValue, ObjId, Object, RuntimeError, Value, Vm};

use crate::{one, text_arg, type_error};

const MAX_COLLECTION_ITEMS: usize = 1_000_000;
const MAX_TEXT_BYTES: usize = 64 * 1024 * 1024;

fn list_value(vm: &mut Vm, items: Vec<Value>) -> Value {
    vm.alloc_object_value(Object::List(items))
}

pub(crate) fn check_items(vm: &Vm, count: usize, name: &str) -> Result<(), RuntimeError> {
    if count > MAX_COLLECTION_ITEMS {
        return Err(vm.runtime_error(
            "CTX301",
            format!("{name} result is too large: {count} items, limit {MAX_COLLECTION_ITEMS}"),
            format!("النتيجة كبيرة جدًا: {count} عنصرًا والحد {MAX_COLLECTION_ITEMS}"),
        ));
    }
    Ok(())
}

pub(crate) fn list_arg(
    vm: &Vm,
    args: &[Value],
    index: usize,
    name: &str,
) -> Result<Vec<Value>, RuntimeError> {
    match args.get(index) {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::List(items) => Ok(items.clone()),
            _ => Err(type_error(vm, &format!("{name} expects a list"))),
        },
        _ => Err(type_error(vm, &format!("{name} expects a list"))),
    }
}

fn list_id(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<ObjId, RuntimeError> {
    match args.get(index) {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::List(_) => Ok(*id),
            _ => Err(type_error(vm, &format!("{name} expects a list"))),
        },
        _ => Err(type_error(vm, &format!("{name} expects a list"))),
    }
}

fn dict_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<DictValue, RuntimeError> {
    match args.get(index) {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::Dict(entries) => Ok(entries.clone()),
            _ => Err(type_error(vm, &format!("{name} expects a dict"))),
        },
        _ => Err(type_error(vm, &format!("{name} expects a dict"))),
    }
}

fn dict_id(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<ObjId, RuntimeError> {
    match args.get(index) {
        Some(Value::Obj(id)) if matches!(vm.heap_get(*id), Object::Dict(_)) => Ok(*id),
        _ => Err(type_error(vm, &format!("{name} expects a dict"))),
    }
}

fn int_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<i64, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value),
        _ => Err(type_error(vm, &format!("{name} expects an integer"))),
    }
}

pub(crate) fn text_value(vm: &Vm, value: Value) -> Option<String> {
    match value {
        Value::Obj(id) => match vm.heap_get(id) {
            Object::Str(text) => Some(text.clone()),
            _ => None,
        },
        _ => None,
    }
}

pub fn push(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = list_id(vm, args, 0, "push")?;
    let value = *args
        .get(1)
        .ok_or_else(|| vm.runtime_error("CTX302", "push expects two arguments", "متوقع وسيطان"))?;
    let length = match vm.heap_get(id) {
        Object::List(items) => items.len(),
        _ => 0,
    };
    check_items(vm, length.saturating_add(1), "push")?;
    if let Object::List(items) = vm.heap_get_mut(id) {
        items.push(value);
    }
    Ok(Value::Obj(id))
}

pub fn pop(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = list_id(vm, args, 0, "pop")?;
    if let Object::List(items) = vm.heap_get_mut(id) {
        items.pop();
    }
    Ok(Value::Obj(id))
}

pub fn remove_at(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = list_id(vm, args, 0, "remove_at")?;
    let raw = int_arg(vm, args, 1, "remove_at")?;
    let len = match vm.heap_get(id) {
        Object::List(items) => items.len(),
        _ => 0,
    };
    let index = if raw < 0 { len as i64 + raw } else { raw };
    if index < 0 || index as usize >= len {
        return Err(vm.runtime_error(
            "CTX304",
            "remove_at index out of range",
            "فهرس remove_at خارج النطاق",
        ));
    }
    let index = index as usize;
    let removed = match vm.heap_get_mut(id) {
        Object::List(items) => items.remove(index),
        _ => Value::Null,
    };
    Ok(removed)
}

pub fn first(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = list_id(vm, args, 0, "first")?;
    Ok(match vm.heap_get(id) {
        Object::List(items) => items.first().copied().unwrap_or(Value::Null),
        _ => Value::Null,
    })
}

pub fn last(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = list_id(vm, args, 0, "last")?;
    Ok(match vm.heap_get(id) {
        Object::List(items) => items.last().copied().unwrap_or(Value::Null),
        _ => Value::Null,
    })
}

pub fn concat(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let left = *args.first().ok_or_else(|| {
        vm.runtime_error("CTX302", "concat expects two arguments", "متوقع وسيطان")
    })?;
    let right = *args.get(1).ok_or_else(|| {
        vm.runtime_error("CTX302", "concat expects two arguments", "متوقع وسيطان")
    })?;
    if let (Some(a), Some(b)) = (text_value(vm, left), text_value(vm, right)) {
        let total = a
            .len()
            .checked_add(b.len())
            .filter(|length| *length <= MAX_TEXT_BYTES)
            .ok_or_else(|| {
                vm.runtime_error("CTX301", "concat result is too large", "النتيجة كبيرة جدًا")
            })?;
        let mut text = String::with_capacity(total);
        text.push_str(&a);
        text.push_str(&b);
        return Ok(vm.alloc_string(text));
    }
    let mut a = list_arg(vm, args, 0, "concat")?;
    let b = list_arg(vm, args, 1, "concat")?;
    let total = a.len().checked_add(b.len()).ok_or_else(|| {
        vm.runtime_error("CTX301", "concat result is too large", "النتيجة كبيرة جدًا")
    })?;
    check_items(vm, total, "concat")?;
    a.reserve(b.len());
    a.extend(b);
    Ok(list_value(vm, a))
}

fn slice_bounds(start: i64, end: i64, len: usize) -> (usize, usize) {
    let len = len as i64;
    let start = if start < 0 {
        (len + start).max(0)
    } else {
        start.min(len)
    };
    let end = if end < 0 {
        (len + end).max(0)
    } else {
        end.min(len)
    };
    if end <= start {
        (start as usize, start as usize)
    } else {
        (start as usize, end as usize)
    }
}

pub fn slice(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let start = int_arg(vm, args, 1, "slice")?;
    let end = int_arg(vm, args, 2, "slice")?;
    match args.first().copied() {
        Some(Value::Obj(id)) => match vm.heap_get(id).clone() {
            Object::List(items) => {
                let (from, to) = slice_bounds(start, end, items.len());
                Ok(list_value(vm, items[from..to].to_vec()))
            }
            Object::Str(text) => {
                let chars: Vec<char> = text.chars().collect();
                let (from, to) = slice_bounds(start, end, chars.len());
                Ok(vm.alloc_string(chars[from..to].iter().collect()))
            }
            _ => Err(type_error(vm, "slice expects a list or string")),
        },
        _ => Err(type_error(vm, "slice expects a list or string")),
    }
}

pub fn reverse(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    match one(vm, args)? {
        Value::Obj(id) => match vm.heap_get(*id).clone() {
            Object::List(mut items) => {
                items.reverse();
                Ok(list_value(vm, items))
            }
            Object::Str(text) => Ok(vm.alloc_string(text.chars().rev().collect())),
            _ => Err(type_error(vm, "reverse expects a list or string")),
        },
        _ => Err(type_error(vm, "reverse expects a list or string")),
    }
}

fn is_number(value: &Value) -> bool {
    matches!(value, Value::Int(_) | Value::Float(_))
}

fn compare_values(vm: &Vm, left: Value, right: Value) -> Ordering {
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => a.cmp(&b),
        (Value::Int(a), Value::Float(b)) => (a as f64).partial_cmp(&b).unwrap_or(Ordering::Equal),
        (Value::Float(a), Value::Int(b)) => a.partial_cmp(&(b as f64)).unwrap_or(Ordering::Equal),
        (Value::Float(a), Value::Float(b)) => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
        (Value::Obj(a), Value::Obj(b)) => match (vm.heap_get(a), vm.heap_get(b)) {
            (Object::Str(a), Object::Str(b)) => a.cmp(b),
            _ => Ordering::Equal,
        },
        _ => Ordering::Equal,
    }
}

fn check_sortable(vm: &Vm, items: &[Value], name: &str) -> Result<(), RuntimeError> {
    let numeric = items.first().is_some_and(is_number);
    let valid = items.iter().all(|item| {
        if numeric {
            is_number(item)
        } else {
            text_value(vm, *item).is_some()
        }
    });
    if valid {
        Ok(())
    } else {
        Err(type_error(
            vm,
            &format!("{name} expects a list of numbers or a list of strings"),
        ))
    }
}

pub fn sort(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let mut items = list_arg(vm, args, 0, "sort")?;
    check_sortable(vm, &items, "sort")?;
    items.sort_by(|a, b| compare_values(vm, *a, *b));
    Ok(list_value(vm, items))
}

pub fn sort_desc(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let mut items = list_arg(vm, args, 0, "sort_desc")?;
    check_sortable(vm, &items, "sort_desc")?;
    items.sort_by(|a, b| compare_values(vm, *b, *a));
    Ok(list_value(vm, items))
}

fn comparator_arg(
    vm: &Vm,
    args: &[Value],
    index: usize,
    name: &str,
) -> Result<Value, RuntimeError> {
    let comparator = *args.get(index).ok_or_else(|| {
        vm.runtime_error(
            "CTX302",
            format!("{name} expects a comparator function"),
            "متوقع دالة مقارنة",
        )
    })?;
    if !vm.is_callable(comparator) {
        return Err(type_error(
            vm,
            &format!("{name} expects a callable comparator"),
        ));
    }
    Ok(comparator)
}

fn compare_with(
    vm: &mut Vm,
    comparator: Value,
    left: Value,
    right: Value,
) -> Result<Ordering, RuntimeError> {
    let result = vm.call_value(comparator, vec![left, right])?;
    match result {
        Value::Int(value) => Ok(value.cmp(&0)),
        Value::Float(value) => Ok(value.partial_cmp(&0.0).unwrap_or(Ordering::Equal)),
        _ => Err(type_error(
            vm,
            "comparator must return a negative, zero or positive number",
        )),
    }
}

/// Stable bottom-up merge sort. Unlike `slice::sort_by`, a comparator that is
/// not a total order cannot make the host panic; comparator errors abort the
/// sort and propagate to the caller.
fn sort_with(
    vm: &mut Vm,
    items: &mut [Value],
    comparator: Value,
    descending: bool,
) -> Result<(), RuntimeError> {
    let len = items.len();
    if len < 2 {
        return Ok(());
    }
    let mut source = items.to_vec();
    let mut target = vec![Value::Null; len];
    let mut width = 1;
    while width < len {
        let mut start = 0;
        while start < len {
            let middle = (start + width).min(len);
            let end = (start + width * 2).min(len);
            let (mut left, mut right, mut out) = (start, middle, start);
            while left < middle && right < end {
                let order = if descending {
                    compare_with(vm, comparator, source[right], source[left])?
                } else {
                    compare_with(vm, comparator, source[left], source[right])?
                };
                if order == Ordering::Greater {
                    target[out] = source[right];
                    right += 1;
                } else {
                    target[out] = source[left];
                    left += 1;
                }
                out += 1;
            }
            while left < middle {
                target[out] = source[left];
                left += 1;
                out += 1;
            }
            while right < end {
                target[out] = source[right];
                right += 1;
                out += 1;
            }
            start = end;
        }
        std::mem::swap(&mut source, &mut target);
        width *= 2;
    }
    items.copy_from_slice(&source);
    Ok(())
}

pub fn sort_by(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let mut items = list_arg(vm, args, 0, "sort_by")?;
    let comparator = comparator_arg(vm, args, 1, "sort_by")?;
    sort_with(vm, &mut items, comparator, false)?;
    Ok(list_value(vm, items))
}

/// Accepts either a callable value or the name of a function, the convention
/// already used by `web_fetch` handlers.
fn callable_by_name(vm: &Vm, value: Value, name: &str) -> Result<Value, RuntimeError> {
    if let Value::Obj(id) = value
        && let Object::Str(text) = vm.heap_get(id).clone()
    {
        if let Some(found) = vm.global_value(&text) {
            return Ok(found);
        }
        return Err(vm.runtime_error(
            "CTX302",
            format!("{name}: no function named '{text}'"),
            format!("{name}: لا توجد دالة باسم '{text}'"),
        ));
    }
    if vm.is_callable(value) {
        Ok(value)
    } else {
        Err(type_error(vm, &format!("{name} expects a function")))
    }
}

pub fn sort_key(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "sort_key")?;
    let key_value = args.get(1).copied().unwrap_or(Value::Null);
    let key_fn = callable_by_name(vm, key_value, "sort_key")?;
    let mut keyed = Vec::with_capacity(items.len());
    for item in items {
        let key = vm.call_value(key_fn, vec![item])?;
        keyed.push((key, item));
    }
    if let Some((first, _)) = keyed.first() {
        let numeric = is_number(first);
        for (key, _) in &keyed {
            if numeric != is_number(key) || (!numeric && text_value(vm, *key).is_none()) {
                return Err(type_error(
                    vm,
                    "sort_key: the key function must return all numbers or all strings",
                ));
            }
        }
    }
    keyed.sort_by(|(left, _), (right, _)| compare_values(vm, *left, *right));
    Ok(list_value(
        vm,
        keyed.into_iter().map(|(_, item)| item).collect(),
    ))
}

pub fn sort_locale(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "sort_locale")?;
    let tag = text_arg(vm, args, 1, "sort_locale")?;
    let case_insensitive = match args.get(2) {
        Some(Value::Bool(value)) => *value,
        Some(_) => return Err(type_error(vm, "sort_locale: the third argument is a bool")),
        None => false,
    };
    let mut texts = Vec::with_capacity(items.len());
    for item in &items {
        let Some(text) = text_value(vm, *item) else {
            return Err(type_error(vm, "sort_locale expects a list of strings"));
        };
        texts.push(text);
    }
    let mut order: Vec<usize> = (0..items.len()).collect();
    match tag.as_str() {
        "ar" => {
            order.sort_by(|left, right| arabic_key(&texts[*left]).cmp(&arabic_key(&texts[*right])))
        }
        "en" => order.sort_by(|left, right| {
            if case_insensitive {
                texts[*left]
                    .to_lowercase()
                    .cmp(&texts[*right].to_lowercase())
            } else {
                texts[*left].cmp(&texts[*right])
            }
        }),
        other => {
            return Err(type_error(
                vm,
                &format!("sort_locale: unsupported locale '{other}'; supported: ar, en"),
            ));
        }
    }
    let sorted = order.into_iter().map(|index| items[index]).collect();
    Ok(list_value(vm, sorted))
}

/// Arabic collation: the alphabet order ا ب ت ث …, with hamza forms next to
/// their base letter and ة/ى/ؤ/ئ next to ه/ي/و. Diacritics are ignored.
fn arabic_key(text: &str) -> Vec<u32> {
    text.chars().filter_map(arabic_rank).collect()
}

fn arabic_rank(ch: char) -> Option<u32> {
    let rank = match ch {
        'ا' | 'أ' | 'إ' | 'آ' | 'ٱ' | 'ء' => 1,
        'ب' => 2,
        'ت' => 3,
        'ث' => 4,
        'ج' => 5,
        'ح' => 6,
        'خ' => 7,
        'د' => 8,
        'ذ' => 9,
        'ر' => 10,
        'ز' => 11,
        'س' => 12,
        'ش' => 13,
        'ص' => 14,
        'ض' => 15,
        'ط' => 16,
        'ظ' => 17,
        'ع' => 18,
        'غ' => 19,
        'ف' => 20,
        'ق' => 21,
        'ك' => 22,
        'ل' => 23,
        'م' => 24,
        'ن' => 25,
        'ه' | 'ة' => 26,
        'و' | 'ؤ' => 27,
        'ي' | 'ى' | 'ئ' => 28,
        '\u{0640}' | '\u{064B}'..='\u{065F}' | '\u{0670}' => return None,
        other => 1000 + other as u32,
    };
    Some(rank)
}

pub fn top_k(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let mut items = list_arg(vm, args, 0, "top_k")?;
    let count = int_arg(vm, args, 1, "top_k")?;
    let comparator = comparator_arg(vm, args, 2, "top_k")?;
    if count <= 0 {
        return Ok(list_value(vm, Vec::new()));
    }
    sort_with(vm, &mut items, comparator, true)?;
    items.truncate(count as usize);
    Ok(list_value(vm, items))
}

pub fn contains(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let needle = *args.get(1).ok_or_else(|| {
        vm.runtime_error("CTX302", "contains expects two arguments", "متوقع وسيطان")
    })?;
    match args.first().copied() {
        Some(Value::Obj(id)) => match vm.heap_get(id).clone() {
            Object::List(items) => Ok(Value::Bool(
                items.iter().any(|item| vm.values_equal(*item, needle)),
            )),
            Object::Str(text) => match text_value(vm, needle) {
                Some(needle) => Ok(Value::Bool(text.contains(&needle))),
                None => Err(type_error(vm, "contains on a string expects a string")),
            },
            _ => Err(type_error(vm, "contains expects a list or string")),
        },
        _ => Err(type_error(vm, "contains expects a list or string")),
    }
}

pub fn index_of(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let needle = *args.get(1).ok_or_else(|| {
        vm.runtime_error("CTX302", "index_of expects two arguments", "متوقع وسيطان")
    })?;
    match args.first().copied() {
        Some(Value::Obj(id)) => match vm.heap_get(id).clone() {
            Object::List(items) => Ok(Value::Int(
                items
                    .iter()
                    .position(|item| vm.values_equal(*item, needle))
                    .map(|index| index as i64)
                    .unwrap_or(-1),
            )),
            Object::Str(text) => match text_value(vm, needle) {
                Some(needle) => Ok(Value::Int(
                    text.find(&needle)
                        .map(|byte| text[..byte].chars().count() as i64)
                        .unwrap_or(-1),
                )),
                None => Err(type_error(vm, "index_of on a string expects a string")),
            },
            _ => Err(type_error(vm, "index_of expects a list or string")),
        },
        _ => Err(type_error(vm, "index_of expects a list or string")),
    }
}

pub fn join(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "join")?;
    let separator = text_arg(vm, args, 1, "join")?;
    let parts = items
        .iter()
        .map(|item| vm.value_to_string(*item))
        .collect::<Vec<_>>();
    let total = parts
        .iter()
        .try_fold(0usize, |total, part| total.checked_add(part.len()))
        .and_then(|length| {
            length.checked_add(
                separator
                    .len()
                    .saturating_mul(parts.len().saturating_sub(1)),
            )
        })
        .filter(|length| *length <= MAX_TEXT_BYTES)
        .ok_or_else(|| {
            vm.runtime_error("CTX301", "join result is too large", "النتيجة كبيرة جدًا")
        })?;
    let mut text = String::with_capacity(total);
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            text.push_str(&separator);
        }
        text.push_str(part);
    }
    Ok(vm.alloc_string(text))
}

pub fn split(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "split")?;
    let separator = text_arg(vm, args, 1, "split")?;
    if separator.is_empty() {
        check_items(vm, text.chars().count(), "split")?;
    } else {
        check_items(vm, text.matches(&separator).count() + 1, "split")?;
    }
    let parts: Vec<Value> = if separator.is_empty() {
        text.chars()
            .map(|ch| vm.alloc_string(ch.to_string()))
            .collect()
    } else {
        text.split(&separator)
            .map(|part| vm.alloc_string(part.to_string()))
            .collect()
    };
    Ok(list_value(vm, parts))
}

pub fn chars(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "chars")?;
    check_items(vm, text.chars().count(), "chars")?;
    let items = text
        .chars()
        .map(|ch| vm.alloc_string(ch.to_string()))
        .collect();
    Ok(list_value(vm, items))
}

pub fn keys(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let entries = dict_arg(vm, args, 0, "keys")?;
    Ok(list_value(
        vm,
        entries.into_iter().map(|(key, _)| key).collect(),
    ))
}

pub fn values(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let entries = dict_arg(vm, args, 0, "values")?;
    Ok(list_value(
        vm,
        entries.into_iter().map(|(_, value)| value).collect(),
    ))
}

pub fn items(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let entries = dict_arg(vm, args, 0, "items")?;
    let pairs = entries
        .into_iter()
        .map(|(key, value)| vm.alloc_object_value(Object::List(vec![key, value])))
        .collect();
    Ok(list_value(vm, pairs))
}

pub fn has_key(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = dict_id(vm, args, 0, "has_key")?;
    let key = *args.get(1).ok_or_else(|| {
        vm.runtime_error("CTX302", "has_key expects two arguments", "متوقع وسيطان")
    })?;
    Ok(Value::Bool(vm.dict_find_in(id, key).is_some()))
}

pub fn remove_key(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = dict_id(vm, args, 0, "remove_key")?;
    let key = *args.get(1).ok_or_else(|| {
        vm.runtime_error("CTX302", "remove_key expects two arguments", "متوقع وسيطان")
    })?;
    Ok(Value::Bool(vm.dict_remove(id, key)))
}

pub fn get(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = dict_id(vm, args, 0, "get")?;
    let key = *args.get(1).ok_or_else(|| {
        vm.runtime_error("CTX302", "get expects three arguments", "متوقع ثلاثة وسائط")
    })?;
    let default = *args.get(2).ok_or_else(|| {
        vm.runtime_error("CTX302", "get expects three arguments", "متوقع ثلاثة وسائط")
    })?;
    Ok(vm.dict_get(id, key).unwrap_or(default))
}

/// First-seen-order deduplication backed by `DictValue`'s hash index. Values
/// that cannot be hashed (lists, dicts) fall back to the structural scan inside
/// `DictValue`, so their behaviour is unchanged.
fn unique_items(vm: &Vm, items: Vec<Value>) -> Vec<Value> {
    let mut seen = DictValue::new(Vec::new());
    for item in items {
        seen.insert(
            item,
            Value::Bool(true),
            |key| vm.hash_key(key),
            |left, right| vm.keys_equal(left, right),
        );
    }
    seen.iter().map(|(key, _)| *key).collect()
}

pub fn unique(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "unique")?;
    Ok(list_value(vm, unique_items(vm, items)))
}

pub fn shuffle(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let mut items = list_arg(vm, args, 0, "shuffle")?;
    let mut state = crate::math::next_random() | 1;
    shuffle_with(&mut items, &mut state);
    Ok(list_value(vm, items))
}

pub fn shuffle_seed(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let mut items = list_arg(vm, args, 0, "shuffle_seed")?;
    let seed = int_arg(vm, args, 1, "shuffle_seed")?;
    let mut state = seed as u64 ^ 0x9E37_79B9_7F4A_7C15;
    shuffle_with(&mut items, &mut state);
    Ok(list_value(vm, items))
}

fn shuffle_with(items: &mut [Value], state: &mut u64) {
    for index in (1..items.len()).rev() {
        let pick = (next_seeded(state) % (index as u64 + 1)) as usize;
        items.swap(index, pick);
    }
}

/// xorshift64*: deterministic for `shuffle_seed`, independent of the global PRNG.
fn next_seeded(state: &mut u64) -> u64 {
    let mut value = *state;
    value ^= value >> 12;
    value ^= value << 25;
    value ^= value >> 27;
    *state = value;
    value.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

pub fn set_union(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let mut items = list_arg(vm, args, 0, "set_union")?;
    items.extend(list_arg(vm, args, 1, "set_union")?);
    Ok(list_value(vm, unique_items(vm, items)))
}

fn scratch_set(vm: &Vm, items: &[Value]) -> DictValue {
    let mut set = DictValue::new(Vec::with_capacity(items.len()));
    for item in items {
        set.insert(
            *item,
            Value::Bool(true),
            |key| vm.hash_key(key),
            |left, right| vm.keys_equal(left, right),
        );
    }
    set
}

fn set_contains(vm: &Vm, set: &DictValue, item: Value) -> bool {
    set.find_index(
        item,
        |key| vm.hash_key(key),
        |left, right| vm.keys_equal(left, right),
    )
    .is_some()
}

pub fn set_intersect(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let left = list_arg(vm, args, 0, "set_intersect")?;
    let right = list_arg(vm, args, 1, "set_intersect")?;
    let right = scratch_set(vm, &right);
    let items = left
        .into_iter()
        .filter(|item| set_contains(vm, &right, *item))
        .collect();
    Ok(list_value(vm, unique_items(vm, items)))
}

pub fn set_diff(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let left = list_arg(vm, args, 0, "set_diff")?;
    let right = list_arg(vm, args, 1, "set_diff")?;
    let right = scratch_set(vm, &right);
    let items = left
        .into_iter()
        .filter(|item| !set_contains(vm, &right, *item))
        .collect();
    Ok(list_value(vm, unique_items(vm, items)))
}

pub fn zip(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let left = list_arg(vm, args, 0, "zip")?;
    let right = list_arg(vm, args, 1, "zip")?;
    let items = left
        .iter()
        .zip(right.iter())
        .map(|(a, b)| vm.alloc_object_value(Object::List(vec![*a, *b])))
        .collect();
    Ok(list_value(vm, items))
}

pub fn enumerate(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "enumerate")?;
    let result = items
        .into_iter()
        .enumerate()
        .map(|(index, value)| {
            vm.alloc_object_value(Object::List(vec![Value::Int(index as i64), value]))
        })
        .collect();
    Ok(list_value(vm, result))
}

pub fn flatten(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "flatten")?;
    let mut result = Vec::new();
    for item in items {
        if let Value::Obj(id) = item
            && let Object::List(inner) = vm.heap_get(id)
        {
            result.extend(inner.iter().copied());
            continue;
        }
        result.push(item);
    }
    check_items(vm, result.len(), "flatten")?;
    Ok(list_value(vm, result))
}

pub fn take(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "take")?;
    let count = int_arg(vm, args, 1, "take")?.max(0) as usize;
    Ok(list_value(vm, items.into_iter().take(count).collect()))
}

pub fn drop(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "drop")?;
    let count = int_arg(vm, args, 1, "drop")?.max(0) as usize;
    Ok(list_value(vm, items.into_iter().skip(count).collect()))
}

pub fn chunk(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "chunk")?;
    let size = int_arg(vm, args, 1, "chunk")?;
    if size <= 0 {
        return Err(type_error(vm, "chunk size must be positive"));
    }
    let size = size as usize;
    let chunk_count = items.len().div_ceil(size);
    check_items(vm, chunk_count, "chunk")?;
    let chunks = items
        .chunks(size)
        .map(|chunk| vm.alloc_object_value(Object::List(chunk.to_vec())))
        .collect();
    Ok(list_value(vm, chunks))
}

pub fn range_step(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let start = int_arg(vm, args, 0, "range_step")?;
    let end = int_arg(vm, args, 1, "range_step")?;
    let step = int_arg(vm, args, 2, "range_step")?;
    if step == 0 {
        return Err(type_error(vm, "range_step step cannot be zero"));
    }
    let mut items = Vec::new();
    let mut current = start;
    while (step > 0 && current < end) || (step < 0 && current > end) {
        items.push(Value::Int(current));
        if items.len() > 1_000_000 {
            return Err(vm.runtime_error("CTX301", "range_step is too large", "النطاق كبير جدًا"));
        }
        current = current.saturating_add(step);
    }
    Ok(list_value(vm, items))
}

pub fn sum_list(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "sum_list")?;
    let mut int_total = 0i64;
    let mut float_total = 0.0f64;
    let mut is_float = false;
    for item in items {
        match item {
            Value::Int(value) => {
                if is_float {
                    float_total += value as f64;
                } else {
                    int_total = int_total.checked_add(value).ok_or_else(|| {
                        vm.runtime_error("CTX301", "integer overflow", "تجاوز سعة العدد الصحيح")
                    })?;
                }
            }
            Value::Float(value) => {
                if !is_float {
                    float_total = int_total as f64;
                    is_float = true;
                }
                float_total += value;
            }
            _ => return Err(type_error(vm, "sum_list expects numbers")),
        }
    }
    Ok(if is_float {
        Value::Float(float_total)
    } else {
        Value::Int(int_total)
    })
}

pub fn min_list(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "min_list")?;
    if items.is_empty() {
        return Ok(Value::Null);
    }
    if !items
        .iter()
        .all(|item| is_number(item) || text_value(vm, *item).is_some())
    {
        return Err(type_error(vm, "min_list expects numbers or strings"));
    }
    Ok(items
        .iter()
        .copied()
        .min_by(|a, b| compare_values(vm, *a, *b))
        .unwrap_or(Value::Null))
}

pub fn max_list(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "max_list")?;
    if items.is_empty() {
        return Ok(Value::Null);
    }
    if !items
        .iter()
        .all(|item| is_number(item) || text_value(vm, *item).is_some())
    {
        return Err(type_error(vm, "max_list expects numbers or strings"));
    }
    Ok(items
        .iter()
        .copied()
        .max_by(|a, b| compare_values(vm, *a, *b))
        .unwrap_or(Value::Null))
}

pub fn repeat_list(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = *args.first().ok_or_else(|| {
        vm.runtime_error(
            "CTX302",
            "repeat_list expects two arguments",
            "متوقع وسيطان",
        )
    })?;
    let count = int_arg(vm, args, 1, "repeat_list")?;
    if !(0..=1_000_000).contains(&count) {
        return Err(type_error(vm, "repeat_list count is out of range"));
    }
    Ok(list_value(vm, vec![value; count as usize]))
}

/// `copy(value)` -> a new list or dict holding the same items (one level).
pub fn copy(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = *args
        .first()
        .ok_or_else(|| type_error(vm, "copy expects one argument"))?;
    match value {
        Value::Obj(id) => match vm.heap_get(id) {
            Object::List(items) => Ok(list_value(vm, items.clone())),
            Object::Dict(entries) => Ok(vm.alloc_object_value(Object::Dict(entries.clone()))),
            _ => Ok(value),
        },
        other => Ok(other),
    }
}

/// `deepcopy(value)` -> a new list or dict with every nested container copied.
pub fn deepcopy(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = *args
        .first()
        .ok_or_else(|| type_error(vm, "deepcopy expects one argument"))?;
    deep_copy(vm, value, 0)
}

fn deep_copy(vm: &mut Vm, value: Value, depth: usize) -> Result<Value, RuntimeError> {
    if depth > 64 {
        return Err(type_error(vm, "deepcopy is nested too deeply"));
    }
    enum Snapshot {
        List(Vec<Value>),
        Dict(Vec<(Value, Value)>),
    }
    let snapshot = match value {
        Value::Obj(id) => match vm.heap_get(id) {
            Object::List(items) => Some(Snapshot::List(items.clone())),
            Object::Dict(entries) => Some(Snapshot::Dict(entries.clone().into_iter().collect())),
            _ => None,
        },
        _ => None,
    };
    match snapshot {
        Some(Snapshot::List(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(deep_copy(vm, item, depth + 1)?);
            }
            Ok(list_value(vm, out))
        }
        Some(Snapshot::Dict(entries)) => {
            let mut out = Vec::with_capacity(entries.len());
            for (key, item) in entries {
                out.push((
                    deep_copy(vm, key, depth + 1)?,
                    deep_copy(vm, item, depth + 1)?,
                ));
            }
            Ok(vm.alloc_object_value(Object::Dict(DictValue::new(out))))
        }
        None => Ok(value),
    }
}
