use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use cortex_vm::{RuntimeError, Value, Vm};

use crate::type_error;

static RANDOM_STATE: AtomicU64 = AtomicU64::new(0x9e3779b97f4a7c15);

fn number(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<f64, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value as f64),
        Some(Value::Float(value)) => Ok(*value),
        _ => Err(type_error(vm, &format!("{name} expects a number"))),
    }
}

fn integer(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<i64, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value),
        _ => Err(type_error(vm, &format!("{name} expects an integer"))),
    }
}

pub fn sqrt(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "sqrt")?.sqrt()))
}

pub fn cbrt(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "cbrt")?.cbrt()))
}

pub fn sin(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "sin")?.sin()))
}

pub fn cos(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "cos")?.cos()))
}

pub fn tan(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "tan")?.tan()))
}

pub fn sinh(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "sinh")?.sinh()))
}

pub fn cosh(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "cosh")?.cosh()))
}

pub fn tanh(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "tanh")?.tanh()))
}

pub fn erf(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(libm::erf(number(vm, args, 0, "erf")?)))
}

pub fn erfc(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(libm::erfc(number(vm, args, 0, "erfc")?)))
}

pub fn log1p(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "log1p")?.ln_1p()))
}

pub fn expm1(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "expm1")?.exp_m1()))
}

pub fn pow(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let base = number(vm, args, 0, "pow")?;
    let exponent = number(vm, args, 1, "pow")?;
    Ok(Value::Float(base.powf(exponent)))
}

pub fn asin(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "asin")?.asin()))
}

pub fn acos(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "acos")?.acos()))
}

pub fn atan(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "atan")?.atan()))
}

pub fn atan2(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(
        number(vm, args, 0, "atan2")?.atan2(number(vm, args, 1, "atan2")?),
    ))
}

pub fn log(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "log")?.ln()))
}

pub fn log10(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "log10")?.log10()))
}

pub fn exp(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "exp")?.exp()))
}

fn integral_result(value: f64) -> Value {
    if !value.is_finite() || !(i64::MIN as f64..=i64::MAX as f64).contains(&value) {
        Value::Float(value)
    } else {
        Value::Int(value as i64)
    }
}

pub fn floor(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(integral_result(number(vm, args, 0, "floor")?.floor()))
}

pub fn ceil(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(integral_result(number(vm, args, 0, "ceil")?.ceil()))
}

pub fn round(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = number(vm, args, 0, "round")?;
    match args.get(1) {
        None => Ok(integral_result(value.round())),
        Some(_) => {
            let digits = integer(vm, args, 1, "round")?;
            if !(0..=15).contains(&digits) {
                return Err(type_error(vm, "round digits must be between 0 and 15"));
            }
            let factor = 10f64.powi(digits as i32);
            Ok(Value::Float((value * factor).round() / factor))
        }
    }
}

pub fn to_fixed(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = number(vm, args, 0, "to_fixed")?;
    let digits = integer(vm, args, 1, "to_fixed")?;
    if !(0..=15).contains(&digits) {
        return Err(type_error(vm, "to_fixed digits must be between 0 and 15"));
    }
    Ok(vm.alloc_string(format!("{value:.digits$}", digits = digits as usize)))
}

fn float_predicate(
    vm: &Vm,
    args: &[Value],
    name: &str,
    predicate: impl Fn(f64) -> bool,
) -> Result<Value, RuntimeError> {
    match args.first() {
        Some(Value::Float(value)) => Ok(Value::Bool(predicate(*value))),
        Some(_) => Ok(Value::Bool(false)),
        None => Err(vm.runtime_error(
            "CTX302",
            format!("{name} expects one argument"),
            "متوقع وسيط واحد",
        )),
    }
}

pub fn is_nan(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    float_predicate(vm, args, "is_nan", f64::is_nan)
}

pub fn is_finite(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    float_predicate(vm, args, "is_finite", f64::is_finite)
}

pub fn is_infinite(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    float_predicate(vm, args, "is_infinite", f64::is_infinite)
}

pub fn pi(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let _ = vm;
    Ok(Value::Float(std::f64::consts::PI))
}

pub fn e(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let _ = vm;
    Ok(Value::Float(std::f64::consts::E))
}

pub(crate) fn next_random() -> u64 {
    let mut state = RANDOM_STATE.load(Ordering::Relaxed);
    if state == 0 {
        state = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos() as u64)
            .unwrap_or(0x2545f4914f6cdd1d)
            | 1;
    }
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    RANDOM_STATE.store(state, Ordering::Relaxed);
    state
}

pub fn random(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let _ = vm;
    let value = (next_random() >> 11) as f64 / (1u64 << 53) as f64;
    Ok(Value::Float(value))
}

pub fn random_int(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let low = integer(vm, args, 0, "random_int")?;
    let high = integer(vm, args, 1, "random_int")?;
    if high < low {
        return Err(type_error(vm, "random_int expects low <= high"));
    }
    let span = (high as i128 - low as i128 + 1) as u128;
    let offset = (next_random() as u128) % span;
    Ok(Value::Int((low as i128 + offset as i128) as i64))
}

pub fn hypot(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(
        number(vm, args, 0, "hypot")?.hypot(number(vm, args, 1, "hypot")?),
    ))
}

pub fn sign(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = number(vm, args, 0, "sign")?;
    Ok(Value::Int(if value > 0.0 {
        1
    } else if value < 0.0 {
        -1
    } else {
        0
    }))
}

pub fn gcd(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let mut a = integer(vm, args, 0, "gcd")?;
    let mut b = integer(vm, args, 1, "gcd")?;
    if a == i64::MIN || b == i64::MIN {
        return Err(vm.runtime_error("CTX301", "integer overflow", "تجاوز سعة العدد الصحيح"));
    }
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let next = a % b;
        a = b;
        b = next;
    }
    Ok(Value::Int(a))
}

pub fn lcm(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let a = integer(vm, args, 0, "lcm")?;
    let b = integer(vm, args, 1, "lcm")?;
    if a == i64::MIN || b == i64::MIN {
        return Err(vm.runtime_error("CTX301", "integer overflow", "تجاوز سعة العدد الصحيح"));
    }
    let a = a.abs();
    let b = b.abs();
    if a == 0 || b == 0 {
        return Ok(Value::Int(0));
    }
    let gcd = {
        let mut x = a;
        let mut y = b;
        while y != 0 {
            let next = x % y;
            x = y;
            y = next;
        }
        x
    };
    a.checked_div(gcd)
        .and_then(|value| value.checked_mul(b))
        .map(Value::Int)
        .ok_or_else(|| vm.runtime_error("CTX301", "integer overflow", "تجاوز سعة العدد الصحيح"))
}

pub fn is_prime(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = integer(vm, args, 0, "is_prime")?;
    if value < 2 {
        return Ok(Value::Bool(false));
    }
    if value % 2 == 0 {
        return Ok(Value::Bool(value == 2));
    }
    let mut divisor = 3i64;
    while divisor <= value / divisor {
        if value % divisor == 0 {
            return Ok(Value::Bool(false));
        }
        divisor += 2;
    }
    Ok(Value::Bool(true))
}

pub fn factorial(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = integer(vm, args, 0, "factorial")?;
    if value < 0 {
        return Err(type_error(vm, "factorial expects a non-negative integer"));
    }
    let mut result = 1i64;
    for factor in 2..=value {
        result = result.checked_mul(factor).ok_or_else(|| {
            vm.runtime_error("CTX301", "integer overflow", "تجاوز سعة العدد الصحيح")
        })?;
    }
    Ok(Value::Int(result))
}

pub fn fib(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = integer(vm, args, 0, "fib")?;
    if value < 0 {
        return Err(type_error(vm, "fib expects a non-negative integer"));
    }
    let mut a = 0i64;
    let mut b = 1i64;
    for _ in 0..value {
        let next = a.checked_add(b).ok_or_else(|| {
            vm.runtime_error("CTX301", "integer overflow", "تجاوز سعة العدد الصحيح")
        })?;
        a = b;
        b = next;
    }
    Ok(Value::Int(a))
}

pub fn deg(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "deg")?.to_degrees()))
}

pub fn rad(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "rad")?.to_radians()))
}

pub fn clamp_num(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    if let [Value::Int(value), Value::Int(low), Value::Int(high)] = args {
        if low > high {
            return Err(clamp_bounds_error(vm));
        }
        return Ok(Value::Int((*value).clamp(*low, *high)));
    }
    let value = number(vm, args, 0, "clamp_num")?;
    let low = number(vm, args, 1, "clamp_num")?;
    let high = number(vm, args, 2, "clamp_num")?;
    if low > high {
        return Err(clamp_bounds_error(vm));
    }
    Ok(Value::Float(value.max(low).min(high)))
}

fn clamp_bounds_error(vm: &Vm) -> RuntimeError {
    vm.runtime_error(
        "CTX302",
        "clamp_num requires low <= high",
        "clamp_num يتطلب أن يكون الحد الأدنى أقل من أو يساوي الحد الأعلى",
    )
}

pub fn lerp(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let a = number(vm, args, 0, "lerp")?;
    let b = number(vm, args, 1, "lerp")?;
    let t = number(vm, args, 2, "lerp")?;
    Ok(Value::Float(a + (b - a) * t))
}

pub fn bit_xor(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Int(
        integer(vm, args, 0, "bit_xor")? ^ integer(vm, args, 1, "bit_xor")?,
    ))
}

pub fn bit_and(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Int(
        integer(vm, args, 0, "bit_and")? & integer(vm, args, 1, "bit_and")?,
    ))
}

pub fn bit_or(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Int(
        integer(vm, args, 0, "bit_or")? | integer(vm, args, 1, "bit_or")?,
    ))
}

pub fn bit_not(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Int(!integer(vm, args, 0, "bit_not")?))
}

pub fn shift_left(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = integer(vm, args, 0, "shift_left")?;
    let count = shift_count(vm, args, 1, "shift_left")?;
    Ok(Value::Int(value.checked_shl(count).unwrap_or(0)))
}

pub fn shift_right(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = integer(vm, args, 0, "shift_right")?;
    let count = shift_count(vm, args, 1, "shift_right")?;
    Ok(Value::Int(value.checked_shr(count).unwrap_or(0)))
}

fn shift_count(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<u32, RuntimeError> {
    let count = integer(vm, args, index, name)?;
    u32::try_from(count)
        .ok()
        .filter(|count| *count < 64)
        .ok_or_else(|| type_error(vm, &format!("{name} count must be between 0 and 63")))
}

fn float_list(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<Vec<f32>, RuntimeError> {
    let Some(Value::Obj(id)) = args.get(index) else {
        return Err(type_error(vm, &format!("{name} expects a list of numbers")));
    };
    let cortex_vm::Object::List(items) = vm.heap_get(*id) else {
        return Err(type_error(vm, &format!("{name} expects a list of numbers")));
    };
    items
        .iter()
        .map(|value| match value {
            Value::Int(value) => Ok(*value as f32),
            Value::Float(value) => Ok(*value as f32),
            _ => Err(type_error(vm, &format!("{name} expects a list of numbers"))),
        })
        .collect()
}

/// `matmul(a, b, rows, inner, columns)` for flat row-major matrices.
pub fn matmul(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let left = float_list(vm, args, 0, "matmul")?;
    let right = float_list(vm, args, 1, "matmul")?;
    let rows = integer(vm, args, 2, "matmul")?;
    let inner = integer(vm, args, 3, "matmul")?;
    let columns = integer(vm, args, 4, "matmul")?;
    if rows < 0 || inner < 0 || columns < 0 {
        return Err(type_error(vm, "matmul dimensions must be non-negative"));
    }
    const MAX_ITEMS: i64 = 1_000_000;
    let input_items = rows
        .checked_mul(inner)
        .and_then(|left| inner.checked_mul(columns).map(|right| left.max(right)));
    let output_items = rows.checked_mul(columns);
    if input_items.is_none_or(|items| items > MAX_ITEMS)
        || output_items.is_none_or(|items| items > MAX_ITEMS)
    {
        return Err(vm.runtime_error(
            "CTX314",
            "matmul dimensions exceed the 1000000 item limit",
            "أبعاد matmul تتجاوز حد 1000000 عنصر",
        ));
    }
    let result = cortex_gpu::reference::matmul(
        &left,
        &right,
        rows as usize,
        inner as usize,
        columns as usize,
    )
    .map_err(|error| vm.runtime_error("CTX302", format!("matmul: {error}"), "خطأ في matmul"))?;
    Ok(vm.alloc_object_value(cortex_vm::Object::List(
        result
            .into_iter()
            .map(|value| Value::Float(f64::from(value)))
            .collect(),
    )))
}

fn matrix_shape(
    vm: &Vm,
    args: &[Value],
    rows_index: usize,
    columns_index: usize,
    name: &str,
    items: usize,
) -> Result<(usize, usize), RuntimeError> {
    let rows = integer(vm, args, rows_index, name)?;
    let columns = integer(vm, args, columns_index, name)?;
    if rows < 0 || columns < 0 {
        return Err(type_error(
            vm,
            &format!("{name} dimensions must be non-negative"),
        ));
    }
    let (rows, columns) = (rows as usize, columns as usize);
    if rows.checked_mul(columns) != Some(items) {
        return Err(type_error(
            vm,
            &format!("{name} shape does not match the list length"),
        ));
    }
    Ok((rows, columns))
}

fn float_list_result(vm: &mut Vm, values: Vec<f32>) -> Value {
    vm.alloc_object_value(cortex_vm::Object::List(
        values
            .into_iter()
            .map(|value| Value::Float(f64::from(value)))
            .collect(),
    ))
}

/// `softmax(values, rows, columns)` over flat row-major rows.
pub fn softmax(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let values = float_list(vm, args, 0, "softmax")?;
    let (rows, columns) = matrix_shape(vm, args, 1, 2, "softmax", values.len())?;
    let result = cortex_gpu::reference::softmax(&values, rows, columns).map_err(|error| {
        vm.runtime_error("CTX302", format!("softmax: {error}"), "خطأ في softmax")
    })?;
    Ok(float_list_result(vm, result))
}

fn epsilon(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<f32, RuntimeError> {
    match args.get(index) {
        None => Ok(1e-5),
        Some(_) => {
            let value = number(vm, args, index, name)?;
            if value < 0.0 || !value.is_finite() {
                return Err(type_error(
                    vm,
                    &format!("{name} epsilon must be finite and non-negative"),
                ));
            }
            Ok(value as f32)
        }
    }
}

/// `layer_norm(values, weight, bias, rows, columns[, epsilon])`.
pub fn layer_norm(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let values = float_list(vm, args, 0, "layer_norm")?;
    let weight = float_list(vm, args, 1, "layer_norm")?;
    let bias = float_list(vm, args, 2, "layer_norm")?;
    let (rows, columns) = matrix_shape(vm, args, 3, 4, "layer_norm", values.len())?;
    let epsilon = epsilon(vm, args, 5, "layer_norm")?;
    let result = cortex_gpu::reference::layer_norm(&values, &weight, &bias, rows, columns, epsilon)
        .map_err(|error| {
            vm.runtime_error(
                "CTX302",
                format!("layer_norm: {error}"),
                "خطأ في layer_norm",
            )
        })?;
    Ok(float_list_result(vm, result))
}

/// `rms_norm(values, weight, rows, columns[, epsilon])`.
pub fn rms_norm(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let values = float_list(vm, args, 0, "rms_norm")?;
    let weight = float_list(vm, args, 1, "rms_norm")?;
    let (rows, columns) = matrix_shape(vm, args, 2, 3, "rms_norm", values.len())?;
    let epsilon = epsilon(vm, args, 4, "rms_norm")?;
    let result = cortex_gpu::reference::rms_norm(&values, &weight, rows, columns, epsilon)
        .map_err(|error| {
            vm.runtime_error("CTX302", format!("rms_norm: {error}"), "خطأ في rms_norm")
        })?;
    Ok(float_list_result(vm, result))
}

fn f64_list(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<Vec<f64>, RuntimeError> {
    let Some(Value::Obj(id)) = args.get(index) else {
        return Err(type_error(vm, &format!("{name} expects a list of numbers")));
    };
    let cortex_vm::Object::List(items) = vm.heap_get(*id) else {
        return Err(type_error(vm, &format!("{name} expects a list of numbers")));
    };
    items
        .iter()
        .map(|value| match value {
            Value::Int(value) => Ok(*value as f64),
            Value::Float(value) => Ok(*value),
            _ => Err(type_error(vm, &format!("{name} expects a list of numbers"))),
        })
        .collect()
}

fn f64_list_value(vm: &mut Vm, values: Vec<f64>) -> Value {
    vm.alloc_object_value(cortex_vm::Object::List(
        values.into_iter().map(Value::Float).collect(),
    ))
}

fn same_length(vm: &Vm, left: &[f64], right: &[f64], name: &str) -> Result<(), RuntimeError> {
    if left.len() != right.len() {
        return Err(type_error(
            vm,
            &format!("{name} expects lists of equal length"),
        ));
    }
    Ok(())
}

fn vector_binary(
    vm: &mut Vm,
    args: &[Value],
    name: &str,
    operation: impl Fn(f64, f64) -> f64,
) -> Result<Value, RuntimeError> {
    let left = f64_list(vm, args, 0, name)?;
    let right = f64_list(vm, args, 1, name)?;
    same_length(vm, &left, &right, name)?;
    Ok(f64_list_value(
        vm,
        left.into_iter()
            .zip(right)
            .map(|(a, b)| operation(a, b))
            .collect(),
    ))
}

pub fn v_add(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    vector_binary(vm, args, "v_add", |a, b| a + b)
}

pub fn v_sub(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    vector_binary(vm, args, "v_sub", |a, b| a - b)
}

pub fn v_mul(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    vector_binary(vm, args, "v_mul", |a, b| a * b)
}

pub fn v_div(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    vector_binary(vm, args, "v_div", |a, b| a / b)
}

pub fn v_scale(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let values = f64_list(vm, args, 0, "v_scale")?;
    let factor = number(vm, args, 1, "v_scale")?;
    Ok(f64_list_value(
        vm,
        values.into_iter().map(|value| value * factor).collect(),
    ))
}

fn vector_unary(
    vm: &mut Vm,
    args: &[Value],
    name: &str,
    operation: impl Fn(f64) -> f64,
) -> Result<Value, RuntimeError> {
    let values = f64_list(vm, args, 0, name)?;
    Ok(f64_list_value(
        vm,
        values.into_iter().map(operation).collect(),
    ))
}

pub fn v_exp(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    vector_unary(vm, args, "v_exp", f64::exp)
}

pub fn v_tanh(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    vector_unary(vm, args, "v_tanh", f64::tanh)
}

pub fn v_relu(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    vector_unary(vm, args, "v_relu", |value| value.max(0.0))
}

pub fn v_sum(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(f64_list(vm, args, 0, "v_sum")?.iter().sum()))
}

pub fn v_max(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let values = f64_list(vm, args, 0, "v_max")?;
    Ok(Value::Float(
        values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    ))
}

pub fn v_min(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let values = f64_list(vm, args, 0, "v_min")?;
    Ok(Value::Float(
        values.iter().copied().fold(f64::INFINITY, f64::min),
    ))
}

pub fn zeros(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let count = integer(vm, args, 0, "zeros")?;
    if !(0..=1_000_000).contains(&count) {
        return Err(vm.runtime_error(
            "CTX314",
            "zeros length must be between 0 and 1000000",
            "طول zeros يجب أن يكون بين 0 و1000000",
        ));
    }
    Ok(f64_list_value(vm, vec![0.0; count as usize]))
}

pub fn filled(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let count = integer(vm, args, 0, "filled")?;
    if !(0..=1_000_000).contains(&count) {
        return Err(vm.runtime_error(
            "CTX314",
            "filled length must be between 0 and 1000000",
            "طول filled يجب أن يكون بين 0 و1000000",
        ));
    }
    let value = number(vm, args, 1, "filled")?;
    Ok(f64_list_value(vm, vec![value; count as usize]))
}

/// `matmul_f64(a, b, rows, inner, columns)` keeps full float64 precision.
pub fn matmul_f64(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let left = f64_list(vm, args, 0, "matmul_f64")?;
    let right = f64_list(vm, args, 1, "matmul_f64")?;
    let rows = integer(vm, args, 2, "matmul_f64")?;
    let inner = integer(vm, args, 3, "matmul_f64")?;
    let columns = integer(vm, args, 4, "matmul_f64")?;
    if rows < 0 || inner < 0 || columns < 0 {
        return Err(type_error(vm, "matmul_f64 dimensions must be non-negative"));
    }
    let (rows, inner, columns) = (rows as usize, inner as usize, columns as usize);
    if left.len() != rows * inner || right.len() != inner * columns {
        return Err(type_error(
            vm,
            "matmul_f64 shape does not match the list lengths",
        ));
    }
    if rows * columns > 1_000_000 {
        return Err(vm.runtime_error(
            "CTX314",
            "matmul_f64 output exceeds the 1000000 item limit",
            "ناتج matmul_f64 يتجاوز حد 1000000 عنصر",
        ));
    }
    let mut result = vec![0.0; rows * columns];
    for row in 0..rows {
        for column in 0..columns {
            let mut sum = 0.0;
            for k in 0..inner {
                sum += left[row * inner + k] * right[k * columns + column];
            }
            result[row * columns + column] = sum;
        }
    }
    Ok(f64_list_value(vm, result))
}
