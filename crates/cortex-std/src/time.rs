use chrono::{Datelike, Timelike};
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

pub fn now_ms(_vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Int(now_millis()))
}

pub fn now_s(_vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Int(now_millis() / 1000))
}

fn string_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<String, RuntimeError> {
    match args.get(index) {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::Str(text) => Ok(text.clone()),
            _ => Err(vm.runtime_error(
                "CTX302",
                format!("{name} expects a string zone"),
                format!("{name} يتوقع منطقة نصية"),
            )),
        },
        _ => Err(vm.runtime_error(
            "CTX302",
            format!("{name} expects a string zone"),
            format!("{name} يتوقع منطقة نصية"),
        )),
    }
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
    let zone = string_arg(vm, args, 0, name)?;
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
    let format = string_arg(vm, args, 2, "format_time")?;
    let text = local.format(&format).to_string();
    Ok(vm.alloc_string(text))
}
