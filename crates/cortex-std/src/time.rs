use crate::type_error;
use chrono::format::{Item, StrftimeItems};
use chrono::{Datelike, TimeZone, Timelike};
use chrono_tz::{OffsetComponents, Tz};
use cortex_vm::{DictValue, Object, RuntimeError, Value, Vm};

#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(not(target_arch = "wasm32"))]
fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
fn now_millis() -> i64 {
    0
}

pub fn now_ms(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Int(vm.fake_now().unwrap_or_else(now_millis)))
}

pub fn now_s(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Int(vm.fake_now().unwrap_or_else(now_millis) / 1000))
}

/// `fake_now(millis)` overrides the clock and returns the previous override
/// (`null` when the system clock was active). `fake_now(null)` restores it.
pub fn fake_now(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let previous = vm.fake_now();
    match args.first() {
        None | Some(Value::Null) => vm.set_fake_now(None),
        Some(Value::Int(value)) => vm.set_fake_now(Some(*value)),
        Some(_) => return Err(type_error(vm, "fake_now expects milliseconds or null")),
    }
    Ok(previous.map(Value::Int).unwrap_or(Value::Null))
}

fn string_arg(
    vm: &Vm,
    args: &[Value],
    index: usize,
    name: &str,
    expected_en: &str,
    expected_ar: &str,
) -> Result<String, RuntimeError> {
    match args.get(index) {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::Str(text) => Ok(text.clone()),
            _ => Err(vm.runtime_error(
                "CTX302",
                format!("{name} expects {expected_en}"),
                format!("{name} {expected_ar}"),
            )),
        },
        _ => Err(vm.runtime_error(
            "CTX302",
            format!("{name} expects {expected_en}"),
            format!("{name} {expected_ar}"),
        )),
    }
}

fn validate_format(vm: &Vm, format: &str, name: &str) -> Result<(), RuntimeError> {
    if StrftimeItems::new(format).any(|item| matches!(item, Item::Error)) {
        return Err(vm.runtime_error(
            "CTX302",
            format!("{name}: invalid strftime specifier"),
            format!("{name}: محدد strftime غير صالح"),
        ));
    }
    Ok(())
}

fn epoch_arg(vm: &Vm, args: &[Value], name: &str) -> Result<i64, RuntimeError> {
    match args.get(1) {
        Some(Value::Int(seconds)) => Ok(*seconds),
        _ => Err(vm.runtime_error(
            "CTX302",
            format!("{name} expects an integer epoch in seconds"),
            format!("{name} يتوقع عدداً صحيحاً بالثواني"),
        )),
    }
}

fn zone_arg(vm: &Vm, args: &[Value], name: &str) -> Result<Tz, RuntimeError> {
    let zone = string_arg(vm, args, 0, name, "a string zone", "يتوقع منطقة نصية")?;
    zone.parse::<Tz>().map_err(|_| {
        vm.runtime_error(
            "CTX302",
            format!("{name} does not know the timezone '{zone}'"),
            format!("{name} لا يعرف المنطقة الزمنية '{zone}'"),
        )
    })
}

fn local_datetime(
    vm: &Vm,
    args: &[Value],
    name: &str,
) -> Result<chrono::DateTime<Tz>, RuntimeError> {
    let zone = zone_arg(vm, args, name)?;
    let seconds = epoch_arg(vm, args, name)?;
    let utc = chrono::DateTime::from_timestamp(seconds, 0).ok_or_else(|| {
        vm.runtime_error(
            "CTX302",
            format!("{name} epoch is out of range"),
            format!("{name} الطابع الزمني خارج النطاق"),
        )
    })?;
    Ok(utc.with_timezone(&zone))
}

pub fn local_time(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let local = local_datetime(vm, args, "local_time")?;
    let offset = local.offset();
    let dst_offset = offset.dst_offset();
    let dst = dst_offset != chrono::Duration::zero();
    let offset_seconds = (offset.base_utc_offset() + dst_offset).num_seconds();
    let entries = vec![
        ("year", Value::Int(i64::from(local.year()))),
        ("month", Value::Int(i64::from(local.month()))),
        ("day", Value::Int(i64::from(local.day()))),
        ("hour", Value::Int(i64::from(local.hour()))),
        ("minute", Value::Int(i64::from(local.minute()))),
        ("second", Value::Int(i64::from(local.second()))),
        (
            "weekday",
            Value::Int(i64::from(local.weekday().num_days_from_sunday())),
        ),
        ("offset_minutes", Value::Int(offset_seconds / 60)),
        ("abbreviation", {
            let text = offset.to_string();
            vm.alloc_string(text)
        }),
        ("dst", Value::Bool(dst)),
    ];
    let entries = entries
        .into_iter()
        .map(|(key, value)| (vm.alloc_string(key.to_string()), value))
        .collect();
    Ok(vm.alloc_object_value(Object::Dict(DictValue::new(entries))))
}

pub fn format_time(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let local = local_datetime(vm, args, "format_time")?;
    let format = string_arg(
        vm,
        args,
        2,
        "format_time",
        "a string format",
        "يتوقع نص تنسيق",
    )?;
    validate_format(vm, &format, "format_time")?;
    let text = local.format(&format).to_string();
    Ok(vm.alloc_string(text))
}

/// `parse_time(text[, zone])` parses RFC 3339 or `YYYY-MM-DD[ HH:MM:SS]`.
pub fn parse_time(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = string_arg(vm, args, 0, "parse_time", "a string", "يتوقع نصاً")?;
    if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(&text) {
        return Ok(Value::Int(parsed.timestamp()));
    }
    let zone = if args.len() > 1 {
        string_arg(
            vm,
            args,
            1,
            "parse_time",
            "a string zone",
            "يتوقع منطقة نصية",
        )?
        .parse::<Tz>()
        .map_err(|_| type_error(vm, "parse_time does not know that timezone"))?
    } else {
        "UTC".parse::<Tz>().expect("UTC is a valid zone")
    };
    for format in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%d"] {
        if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(&text, format)
            && let Some(local) = zone.from_local_datetime(&naive).single()
        {
            return Ok(Value::Int(local.timestamp()));
        }
        if let Ok(date) = chrono::NaiveDate::parse_from_str(&text, format) {
            let naive = date.and_hms_opt(0, 0, 0).expect("midnight is valid");
            if let Some(local) = zone.from_local_datetime(&naive).single() {
                return Ok(Value::Int(local.timestamp()));
            }
        }
    }
    Err(type_error(
        vm,
        "parse_time expects RFC 3339 or YYYY-MM-DD[ HH:MM:SS]",
    ))
}

pub fn time_add(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let epoch = match args.first() {
        Some(Value::Int(value)) => *value,
        _ => return Err(type_error(vm, "time_add expects an integer epoch")),
    };
    let seconds = match args.get(1) {
        Some(Value::Int(value)) => *value,
        _ => return Err(type_error(vm, "time_add expects integer seconds")),
    };
    epoch.checked_add(seconds).map(Value::Int).ok_or_else(|| {
        vm.runtime_error(
            "CTX301",
            "integer overflow in time_add",
            "تجاوز سعة العدد الصحيح في time_add",
        )
    })
}

pub fn time_diff(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let left = match args.first() {
        Some(Value::Int(value)) => *value,
        _ => return Err(type_error(vm, "time_diff expects integer epochs")),
    };
    let right = match args.get(1) {
        Some(Value::Int(value)) => *value,
        _ => return Err(type_error(vm, "time_diff expects integer epochs")),
    };
    left.checked_sub(right).map(Value::Int).ok_or_else(|| {
        vm.runtime_error(
            "CTX301",
            "integer overflow in time_diff",
            "تجاوز سعة العدد الصحيح في time_diff",
        )
    })
}

pub fn format_epoch(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let epoch = match args.first() {
        Some(Value::Int(value)) => *value,
        _ => return Err(type_error(vm, "format_epoch expects an integer epoch")),
    };
    let format = string_arg(
        vm,
        args,
        1,
        "format_epoch",
        "a string format",
        "يتوقع نص تنسيق",
    )?;
    validate_format(vm, &format, "format_epoch")?;
    let time = chrono::DateTime::from_timestamp(epoch, 0)
        .ok_or_else(|| type_error(vm, "format_epoch epoch is out of range"))?;
    Ok(vm.alloc_string(time.format(&format).to_string()))
}
