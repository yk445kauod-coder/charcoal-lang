use std::cmp::Ordering;
use std::collections::HashMap;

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
            "CTX314",
            format!("{name} exceeds the 1000000 item limit"),
            "النتيجة تتجاوز حد 1000000 عنصر",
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
                vm.runtime_error("CTX314", "concat result is too large", "النتيجة كبيرة جدًا")
            })?;
        let mut text = String::with_capacity(total);
        text.push_str(&a);
        text.push_str(&b);
        return Ok(vm.alloc_string(text));
    }
    let mut a = list_arg(vm, args, 0, "concat")?;
    let b = list_arg(vm, args, 1, "concat")?;
    let total = a.len().checked_add(b.len()).ok_or_else(|| {
        vm.runtime_error("CTX314", "concat result is too large", "النتيجة كبيرة جدًا")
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
            Object::Native(native) => {
                let tensor = native
                    .downcast_ref::<cortex_vm::Tensor>()
                    .ok_or_else(|| type_error(vm, "slice expects a list, string or tensor"))?
                    .slice_axis(0, start as isize, end as isize)
                    .map_err(|message| {
                        vm.runtime_error("CTX302", message, "شريحة Tensor غير صالحة")
                    })?;
                Ok(
                    vm.alloc_object_value(Object::Native(cortex_vm::NativeValue::new(
                        "tensor", tensor,
                    ))),
                )
            }
            _ => Err(type_error(vm, "slice expects a list, string or tensor")),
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

fn numeric_value(vm: &Vm, value: Value) -> Option<f64> {
    match value {
        Value::Int(value) => Some(value as f64),
        Value::Float(value) => Some(value),
        Value::Obj(id) => match vm.heap_get(id) {
            Object::Decimal(value) => Some(value.to_f64()),
            _ => None,
        },
        _ => None,
    }
}

fn is_number(vm: &Vm, value: Value) -> bool {
    numeric_value(vm, value).is_some()
}

fn compare_values(vm: &Vm, left: Value, right: Value) -> Ordering {
    if let (Some(a), Some(b)) = (numeric_value(vm, left), numeric_value(vm, right)) {
        return a.total_cmp(&b);
    }
    match (left, right) {
        (Value::Obj(a), Value::Obj(b)) => match (vm.heap_get(a), vm.heap_get(b)) {
            (Object::Str(a), Object::Str(b)) => a.cmp(b),
            _ => Ordering::Equal,
        },
        _ => Ordering::Equal,
    }
}

fn check_sortable(vm: &Vm, items: &[Value], name: &str) -> Result<(), RuntimeError> {
    let numeric = items.first().is_some_and(|value| is_number(vm, *value));
    let valid = items.iter().all(|item| {
        if numeric {
            is_number(vm, *item)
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
    if args.len() < 2 {
        let mut items = list_arg(vm, args, 0, "sort_desc")?;
        check_sortable(vm, &items, "sort_desc")?;
        items.sort_by(|a, b| compare_values(vm, *b, *a));
        return Ok(list_value(vm, items));
    }
    let items = list_arg(vm, args, 0, "sort_desc")?;
    let key_fn = callable_by_name(vm, args[1], "sort_desc")?;
    let mut keyed = Vec::with_capacity(items.len());
    for item in items {
        let key = vm.call_value(key_fn, vec![item])?;
        keyed.push((key, item));
    }
    keyed.sort_by(|(left, _), (right, _)| compare_values(vm, *right, *left));
    Ok(list_value(
        vm,
        keyed.into_iter().map(|(_, item)| item).collect(),
    ))
}

fn iterable_items(
    vm: &mut Vm,
    args: &[Value],
    index: usize,
    name: &str,
) -> Result<Vec<Value>, RuntimeError> {
    let Some(value) = args.get(index).copied() else {
        return Err(vm.runtime_error(
            "CTX302",
            format!("{name} expects an iterable"),
            format!("{name} تتوقع قيمة قابلة للتكرار"),
        ));
    };
    let iterable = vm.iterate(value)?;
    let Value::Obj(id) = iterable else {
        return Err(type_error(
            vm,
            "comprehension expects a list, string or dictionary",
        ));
    };
    let Object::List(items) = vm.heap_get(id) else {
        return Err(type_error(
            vm,
            "comprehension expects a list, string or dictionary",
        ));
    };
    Ok(items.clone())
}

pub fn list_comprehension(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = iterable_items(vm, args, 0, "_list_comp")?;
    let map = callable_by_name(
        vm,
        args.get(1).copied().unwrap_or(Value::Null),
        "_list_comp",
    )?;
    let predicate = match args.get(2).copied() {
        Some(value) => Some(callable_by_name(vm, value, "_list_comp")?),
        None => None,
    };
    let mut output = Vec::new();
    for item in items {
        if let Some(predicate) = predicate {
            let keep = vm.call_value(predicate, vec![item])?;
            if !vm.is_truthy(keep) {
                continue;
            }
        }
        output.push(vm.call_value(map, vec![item])?);
    }
    Ok(list_value(vm, output))
}

pub fn dict_comprehension(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = iterable_items(vm, args, 0, "_dict_comp")?;
    let key_fn = callable_by_name(
        vm,
        args.get(1).copied().unwrap_or(Value::Null),
        "_dict_comp",
    )?;
    let value_fn = callable_by_name(
        vm,
        args.get(2).copied().unwrap_or(Value::Null),
        "_dict_comp",
    )?;
    let predicate = match args.get(3).copied() {
        Some(value) => Some(callable_by_name(vm, value, "_dict_comp")?),
        None => None,
    };
    let mut entries: Vec<(Value, Value)> = Vec::new();
    for item in items {
        if let Some(predicate) = predicate {
            let keep = vm.call_value(predicate, vec![item])?;
            if !vm.is_truthy(keep) {
                continue;
            }
        }
        let key = vm.call_value(key_fn, vec![item])?;
        let value = vm.call_value(value_fn, vec![item])?;
        if let Some(slot) = entries
            .iter_mut()
            .find(|(candidate, _)| vm.values_equal(*candidate, key))
        {
            slot.1 = value;
        } else {
            entries.push((key, value));
        }
    }
    Ok(vm.alloc_object_value(Object::Dict(DictValue::new(entries))))
}

pub fn map(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "map")?;
    let function = callable_by_name(vm, args.get(1).copied().unwrap_or(Value::Null), "map")?;
    let mut output = Vec::with_capacity(items.len());
    for item in items {
        output.push(vm.call_value(function, vec![item])?);
    }
    Ok(list_value(vm, output))
}

pub fn filter(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "filter")?;
    let function = callable_by_name(vm, args.get(1).copied().unwrap_or(Value::Null), "filter")?;
    let mut output = Vec::new();
    for item in items {
        let keep = vm.call_value(function, vec![item])?;
        if vm.is_truthy(keep) {
            output.push(item);
        }
    }
    Ok(list_value(vm, output))
}

pub fn reduce(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "reduce")?;
    let function = callable_by_name(vm, args.get(1).copied().unwrap_or(Value::Null), "reduce")?;
    let mut iter = items.into_iter();
    let mut accumulator = match args.get(2).copied() {
        Some(value) => value,
        None => iter.next().ok_or_else(|| {
            vm.runtime_error(
                "CTX302",
                "reduce on an empty list needs an initial value",
                "reduce على قائمة فارغة يحتاج قيمة ابتدائية",
            )
        })?,
    };
    for item in iter {
        accumulator = vm.call_value(function, vec![accumulator, item])?;
    }
    Ok(accumulator)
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
        let numeric = is_number(vm, *first);
        for (key, _) in &keyed {
            if numeric != is_number(vm, *key) || (!numeric && text_value(vm, *key).is_none()) {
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
        _ => order.sort_by(|left, right| {
            if case_insensitive {
                texts[*left]
                    .to_lowercase()
                    .cmp(&texts[*right].to_lowercase())
            } else {
                texts[*left].cmp(&texts[*right])
            }
        }),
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
            Object::Set(set) => Ok(Value::Bool(set_contains(vm, &set, needle))),
            _ => Err(type_error(vm, "contains expects a list, set or string")),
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
            vm.runtime_error("CTX314", "join result is too large", "النتيجة كبيرة جدًا")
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
    if set_value(vm, args.first()).is_some() {
        return set_to_list(vm, args);
    }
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
    let mut state = crate::math::next_random(vm) | 1;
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

fn set_operand(
    vm: &Vm,
    args: &[Value],
    index: usize,
    name: &str,
) -> Result<(Vec<Value>, bool), RuntimeError> {
    let label = if index == 0 { "first" } else { "second" };
    match args.get(index) {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::List(items) => Ok((items.clone(), false)),
            Object::Set(set) => Ok((set.iter().map(|(key, _)| *key).collect(), true)),
            _ => Err(type_error(
                vm,
                &format!("{name} expects a list or set as its {label} argument"),
            )),
        },
        _ => Err(type_error(
            vm,
            &format!("{name} expects a list or set as its {label} argument"),
        )),
    }
}

fn set_result(vm: &mut Vm, items: Vec<Value>) -> Value {
    vm.alloc_object_value(Object::Set(scratch_set(vm, &items)))
}

pub fn set_union(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let (mut items, left_is_set) = set_operand(vm, args, 0, "set_union")?;
    let (right, _) = set_operand(vm, args, 1, "set_union")?;
    items.extend(right);
    let items = unique_items(vm, items);
    if left_is_set {
        Ok(set_result(vm, items))
    } else {
        Ok(list_value(vm, items))
    }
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
    let (left, left_is_set) = set_operand(vm, args, 0, "set_intersect")?;
    let (right, _) = set_operand(vm, args, 1, "set_intersect")?;
    let right = scratch_set(vm, &right);
    let items = left
        .into_iter()
        .filter(|item| set_contains(vm, &right, *item))
        .collect();
    let items = unique_items(vm, items);
    if left_is_set {
        Ok(set_result(vm, items))
    } else {
        Ok(list_value(vm, items))
    }
}

pub fn set_diff(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let (left, left_is_set) = set_operand(vm, args, 0, "set_diff")?;
    let (right, _) = set_operand(vm, args, 1, "set_diff")?;
    let right = scratch_set(vm, &right);
    let items = left
        .into_iter()
        .filter(|item| !set_contains(vm, &right, *item))
        .collect();
    let items = unique_items(vm, items);
    if left_is_set {
        Ok(set_result(vm, items))
    } else {
        Ok(list_value(vm, items))
    }
}

fn set_value(vm: &Vm, value: Option<&Value>) -> Option<DictValue> {
    let Some(Value::Obj(id)) = value else {
        return None;
    };
    match vm.heap_get(*id) {
        Object::Set(set) => Some(set.clone()),
        _ => None,
    }
}

fn set_id(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<ObjId, RuntimeError> {
    let Some(Value::Obj(id)) = args.get(index) else {
        return Err(type_error(vm, &format!("{name} expects a set")));
    };
    if matches!(vm.heap_get(*id), Object::Set(_)) {
        Ok(*id)
    } else {
        Err(type_error(vm, &format!("{name} expects a set")))
    }
}

pub fn set_new(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let mut set = DictValue::new(Vec::new());
    if let Some(value) = args.first().copied() {
        let Value::Obj(items) = vm.iterate(value)? else {
            return Err(type_error(vm, "set expects an iterable"));
        };
        let items = match vm.heap_get(items) {
            Object::List(items) => items.clone(),
            _ => Vec::new(),
        };
        for item in items {
            set.insert(
                item,
                Value::Bool(true),
                |key| vm.hash_key(key),
                |a, b| vm.keys_equal(a, b),
            );
        }
    }
    Ok(vm.alloc_object_value(Object::Set(set)))
}

pub fn set_add(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = set_id(vm, args, 0, "add")?;
    let item = *args
        .get(1)
        .ok_or_else(|| vm.runtime_error("CTX302", "add expects two arguments", "متوقع وسيطان"))?;
    let mut set = set_value(vm, args.first()).ok_or_else(|| type_error(vm, "add expects a set"))?;
    set.insert(
        item,
        Value::Bool(true),
        |key| vm.hash_key(key),
        |a, b| vm.keys_equal(a, b),
    );
    *vm.heap_get_mut(id) = Object::Set(set);
    Ok(args[0])
}

pub fn set_remove(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = set_id(vm, args, 0, "remove")?;
    let item = *args.get(1).ok_or_else(|| {
        vm.runtime_error("CTX302", "remove expects two arguments", "متوقع وسيطان")
    })?;
    let mut set =
        set_value(vm, args.first()).ok_or_else(|| type_error(vm, "remove expects a set"))?;
    let position = set.find_index(item, |key| vm.hash_key(key), |a, b| vm.keys_equal(a, b));
    if let Some(position) = position {
        set.remove_at(position);
    }
    *vm.heap_get_mut(id) = Object::Set(set);
    Ok(Value::Bool(position.is_some()))
}

pub fn set_to_list(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let set = set_value(vm, args.first()).ok_or_else(|| type_error(vm, "values expects a set"))?;
    Ok(list_value(vm, set.iter().map(|(key, _)| *key).collect()))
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
            return Err(vm.runtime_error("CTX314", "range_step is too large", "النطاق كبير جدًا"));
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
        .all(|item| is_number(vm, *item) || text_value(vm, *item).is_some())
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
        .all(|item| is_number(vm, *item) || text_value(vm, *item).is_some())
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
        return Err(vm.runtime_error(
            "CTX314",
            "repeat_list count must be between 0 and 1000000",
            "يجب أن يكون عدد تكرار repeat_list بين 0 و1000000",
        ));
    }
    Ok(list_value(vm, vec![value; count as usize]))
}

/// `copy(value)` clones lists and dictionaries one level deep.
pub fn copy(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = *args.first().unwrap_or(&Value::Null);
    match value {
        Value::Obj(id) => match vm.heap_get(id).clone() {
            Object::List(items) => Ok(list_value(vm, items)),
            Object::Dict(dict) => Ok(
                vm.alloc_object_value(Object::Dict(DictValue::new(dict.iter().copied().collect())))
            ),
            _ => Ok(value),
        },
        _ => Ok(value),
    }
}

/// `deepcopy(value)` recursively clones lists and dictionaries.
pub fn deepcopy(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let mut seen = HashMap::new();
    deep_copy(vm, *args.first().unwrap_or(&Value::Null), &mut seen, 0)
}

const MAX_COPY_DEPTH: usize = 1_000;

fn deep_copy(
    vm: &mut Vm,
    value: Value,
    seen: &mut HashMap<ObjId, Value>,
    depth: usize,
) -> Result<Value, RuntimeError> {
    if depth > MAX_COPY_DEPTH {
        return Err(vm.runtime_error(
            "CTX302",
            "value is too deeply nested to copy",
            "القيمة متداخلة بعمق كبير جدًا للنسخ",
        ));
    }
    let Value::Obj(id) = value else {
        return Ok(value);
    };
    if let Some(copied) = seen.get(&id) {
        return Ok(*copied);
    }
    match vm.heap_get(id).clone() {
        Object::List(items) => {
            let placeholder = vm.alloc_object_value(Object::List(Vec::new()));
            seen.insert(id, placeholder);
            let mut copied = Vec::with_capacity(items.len());
            for item in items {
                copied.push(deep_copy(vm, item, seen, depth + 1)?);
            }
            let Value::Obj(copy_id) = placeholder else {
                unreachable!();
            };
            *vm.heap_get_mut(copy_id) = Object::List(copied);
            Ok(placeholder)
        }
        Object::Dict(dict) => {
            let placeholder = vm.alloc_object_value(Object::Dict(DictValue::new(Vec::new())));
            seen.insert(id, placeholder);
            let mut entries = Vec::with_capacity(dict.len());
            for (key, item) in dict.iter() {
                entries.push((
                    deep_copy(vm, *key, seen, depth + 1)?,
                    deep_copy(vm, *item, seen, depth + 1)?,
                ));
            }
            let Value::Obj(copy_id) = placeholder else {
                unreachable!();
            };
            *vm.heap_get_mut(copy_id) = Object::Dict(DictValue::new(entries));
            Ok(placeholder)
        }
        _ => Ok(value),
    }
}

/// `top_k_key(list, count, key_fn)` returns the highest keys in descending order.
pub fn top_k_key(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "top_k_key")?;
    let count = int_arg(vm, args, 1, "top_k_key")?;
    let key_value = args.get(2).copied().unwrap_or(Value::Null);
    let key_fn = callable_by_name(vm, key_value, "top_k_key")?;
    if count <= 0 {
        return Ok(list_value(vm, Vec::new()));
    }
    let mut keyed = Vec::with_capacity(items.len());
    for item in items {
        let key = vm.call_value(key_fn, vec![item])?;
        keyed.push((key, item));
    }
    keyed.sort_by(|(left, _), (right, _)| compare_values(vm, *right, *left));
    keyed.truncate(count as usize);
    Ok(list_value(
        vm,
        keyed.into_iter().map(|(_, item)| item).collect(),
    ))
}

/// `without_key(dict, key)` returns a copy with `key` removed.
pub fn without_key(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = dict_id(vm, args, 0, "without_key")?;
    let key = *args.get(1).ok_or_else(|| {
        vm.runtime_error(
            "CTX302",
            "without_key expects two arguments",
            "متوقع وسيطان",
        )
    })?;
    let Object::Dict(dict) = vm.heap_get(id).clone() else {
        return Err(type_error(vm, "without_key expects a dict"));
    };
    let entries = dict
        .iter()
        .filter(|(candidate, _)| !vm.keys_equal(*candidate, key))
        .map(|(candidate, value)| (*candidate, *value))
        .collect();
    Ok(vm.alloc_object_value(Object::Dict(DictValue::new(entries))))
}

/// `batch(items, size)` splits a list into consecutive chunks.
pub fn batch(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "batch")?;
    let size = int_arg(vm, args, 1, "batch")?;
    if size <= 0 {
        return Err(type_error(vm, "batch size must be positive"));
    }
    check_items(vm, items.len(), "batch")?;
    let batches = items
        .chunks(size as usize)
        .map(|chunk| list_value(vm, chunk.to_vec()))
        .collect();
    Ok(list_value(vm, batches))
}

/// `split_dataset(items, train_ratio)` returns `[train, test]`.
pub fn split_dataset(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "split_dataset")?;
    let ratio = match args.get(1) {
        Some(Value::Int(value)) => *value as f64,
        Some(Value::Float(value)) => *value,
        _ => return Err(type_error(vm, "split_dataset expects a numeric ratio")),
    };
    if !(0.0..=1.0).contains(&ratio) {
        return Err(type_error(
            vm,
            "split_dataset ratio must be between 0 and 1",
        ));
    }
    let split = ((items.len() as f64) * ratio).round() as usize;
    let train = list_value(vm, items[..split].to_vec());
    let test = list_value(vm, items[split..].to_vec());
    Ok(list_value(vm, vec![train, test]))
}

/// `count_by(items, key_fn)` counts items by the key function.
pub fn count_by(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "count_by")?;
    let key_fn = callable_by_name(vm, args.get(1).copied().unwrap_or(Value::Null), "count_by")?;
    let mut counts = DictValue::new(Vec::new());
    for item in items {
        let key = vm.call_value(key_fn, vec![item])?;
        let current = counts
            .find_index(key, |k| vm.hash_key(k), |a, b| vm.keys_equal(a, b))
            .map(|position| counts[position].1)
            .unwrap_or(Value::Int(0));
        let next = match current {
            Value::Int(value) => Value::Int(value + 1),
            _ => Value::Int(1),
        };
        counts.insert(key, next, |k| vm.hash_key(k), |a, b| vm.keys_equal(a, b));
    }
    Ok(vm.alloc_object_value(Object::Dict(counts)))
}

/// `group_by(items, key_fn)` groups items into lists by the key function.
pub fn group_by(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "group_by")?;
    let key_fn = callable_by_name(vm, args.get(1).copied().unwrap_or(Value::Null), "group_by")?;
    let mut groups = DictValue::new(Vec::new());
    for item in items {
        let key = vm.call_value(key_fn, vec![item])?;
        let position = groups.find_index(key, |k| vm.hash_key(k), |a, b| vm.keys_equal(a, b));
        match position {
            Some(position) => {
                let Value::Obj(bucket_id) = groups[position].1 else {
                    continue;
                };
                let Object::List(mut bucket) = vm.heap_get(bucket_id).clone() else {
                    continue;
                };
                bucket.push(item);
                let bucket = list_value(vm, bucket);
                groups.set_value(position, bucket);
            }
            None => {
                let bucket = list_value(vm, vec![item]);
                groups.insert(key, bucket, |k| vm.hash_key(k), |a, b| vm.keys_equal(a, b));
            }
        }
    }
    Ok(vm.alloc_object_value(Object::Dict(groups)))
}

/// `chain(list_of_lists)` concatenates one level.
pub fn chain(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let lists = list_arg(vm, args, 0, "chain")?;
    let mut output = Vec::new();
    for list in lists {
        let Value::Obj(id) = list else {
            return Err(type_error(vm, "chain expects a list of lists"));
        };
        let Object::List(items) = vm.heap_get(id).clone() else {
            return Err(type_error(vm, "chain expects a list of lists"));
        };
        output.extend(items);
    }
    check_items(vm, output.len(), "chain")?;
    Ok(list_value(vm, output))
}

/// `product(a, b)` returns the Cartesian product as a list of pairs.
pub fn product(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let left = list_arg(vm, args, 0, "product")?;
    let right = list_arg(vm, args, 1, "product")?;
    check_items(vm, left.len().saturating_mul(right.len()), "product")?;
    let mut output = Vec::with_capacity(left.len() * right.len());
    for a in left {
        for b in &right {
            output.push(list_value(vm, vec![a, *b]));
        }
    }
    Ok(list_value(vm, output))
}

/// `combinations(items, k)` returns every k-element combination.
pub fn combinations(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "combinations")?;
    let k = int_arg(vm, args, 1, "combinations")?;
    if k < 0 {
        return Err(type_error(vm, "combinations k must be non-negative"));
    }
    let k = k as usize;
    if k > items.len() {
        return Ok(list_value(vm, Vec::new()));
    }
    let mut output = Vec::new();
    let mut indices: Vec<usize> = (0..k).collect();
    loop {
        output.push(list_value(
            vm,
            indices.iter().map(|index| items[*index]).collect(),
        ));
        let Some(position) = (0..k).rev().find(|i| indices[*i] != i + items.len() - k) else {
            break;
        };
        indices[position] += 1;
        for next in position + 1..k {
            indices[next] = indices[next - 1] + 1;
        }
    }
    check_items(vm, output.len(), "combinations")?;
    Ok(list_value(vm, output))
}

/// `zip_longest(a, b, fill)` pads the shorter list with `fill`.
pub fn zip_longest(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let left = list_arg(vm, args, 0, "zip_longest")?;
    let right = list_arg(vm, args, 1, "zip_longest")?;
    let fill = args.get(2).copied().unwrap_or(Value::Null);
    let length = left.len().max(right.len());
    check_items(vm, length, "zip_longest")?;
    let mut output = Vec::with_capacity(length);
    for index in 0..length {
        output.push(list_value(
            vm,
            vec![
                left.get(index).copied().unwrap_or(fill),
                right.get(index).copied().unwrap_or(fill),
            ],
        ));
    }
    Ok(list_value(vm, output))
}
