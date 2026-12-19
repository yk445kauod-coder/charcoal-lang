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
    Ok(integral_result(number(vm, args, 0, "round")?.round()))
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
            "CTX301",
            "matmul dimensions are too large",
            "أبعاد matmul كبيرة جدًا",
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

pub fn tanh(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(number(vm, args, 0, "tanh")?.tanh()))
}

/// Abramowitz & Stegun 7.1.26; absolute error below 1.5e-7, enough for GELU.
fn erf_approx(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let poly = t
        * (0.254_829_592
            + t * (-0.284_496_736
                + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    sign * (1.0 - poly * (-x * x).exp())
}

pub fn erf(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(erf_approx(number(vm, args, 0, "erf")?)))
}

/// `pow(base, exponent)` or `pow(base, exponent, modulus)` for integers.
pub fn pow(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() == 3 {
        let base = integer(vm, args, 0, "pow")?;
        let exponent = integer(vm, args, 1, "pow")?;
        let modulus = integer(vm, args, 2, "pow")?;
        if modulus == 0 {
            return Err(type_error(vm, "pow modulus must be non-zero"));
        }
        if exponent < 0 {
            return Err(type_error(
                vm,
                "pow with a modulus needs a non-negative exponent",
            ));
        }
        let modulus = modulus as i128;
        let mut result: i128 = 1;
        let mut factor: i128 = (base as i128).rem_euclid(modulus);
        let mut exponent = exponent;
        while exponent > 0 {
            if exponent & 1 == 1 {
                result = (result * factor).rem_euclid(modulus);
            }
            factor = (factor * factor).rem_euclid(modulus);
            exponent >>= 1;
        }
        return Ok(Value::Int(result as i64));
    }
    if let (Some(Value::Int(base)), Some(Value::Int(exponent))) = (args.first(), args.get(1))
        && *exponent >= 0
    {
        let exponent =
            u32::try_from(*exponent).map_err(|_| type_error(vm, "pow exponent is too large"))?;
        return match base.checked_pow(exponent) {
            Some(value) => Ok(Value::Int(value)),
            None => Err(vm.runtime_error(
                "CTX301",
                "pow result overflows an integer; use floats or the modular form",
                "ناتج pow يتجاوز حدود العدد الصحيح",
            )),
        };
    }
    Ok(Value::Float(
        number(vm, args, 0, "pow")?.powf(number(vm, args, 1, "pow")?),
    ))
}

pub fn seed(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let mut state = (integer(vm, args, 0, "seed")? as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    RANDOM_STATE.store(state, Ordering::Relaxed);
    Ok(Value::Null)
}

fn number_list(
    vm: &Vm,
    args: &[Value],
    index: usize,
    name: &str,
) -> Result<Vec<f64>, RuntimeError> {
    match args.get(index) {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            cortex_vm::Object::List(items) => items
                .iter()
                .map(|item| match item {
                    Value::Int(value) => Ok(*value as f64),
                    Value::Float(value) => Ok(*value),
                    _ => Err(type_error(vm, &format!("{name} expects a list of numbers"))),
                })
                .collect(),
            _ => Err(type_error(vm, &format!("{name} expects a list of numbers"))),
        },
        _ => Err(type_error(vm, &format!("{name} expects a list of numbers"))),
    }
}

/// `logsumexp(values, rows, columns)` -> one value per row.
pub fn logsumexp(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let values = number_list(vm, args, 0, "logsumexp")?;
    let (rows, columns) = matrix_shape(vm, args, 1, 2, "logsumexp", values.len())?;
    let mut out = Vec::with_capacity(rows);
    for row in values.chunks(columns.max(1)) {
        let max = row.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let sum: f64 = row.iter().map(|value| (value - max).exp()).sum();
        out.push(max + sum.ln());
    }
    Ok(vm.alloc_object_value(cortex_vm::Object::List(
        out.into_iter().map(Value::Float).collect(),
    )))
}

/// `cross_entropy(logits, targets, rows, columns)` -> mean loss over rows,
/// with one class index per row in `targets`.
pub fn cross_entropy(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let logits = number_list(vm, args, 0, "cross_entropy")?;
    let targets = number_list(vm, args, 1, "cross_entropy")?;
    let (rows, columns) = matrix_shape(vm, args, 2, 3, "cross_entropy", logits.len())?;
    if targets.len() != rows {
        return Err(type_error(
            vm,
            "cross_entropy needs one target index per row",
        ));
    }
    let mut total = 0.0;
    for (row_index, row) in logits.chunks(columns.max(1)).enumerate() {
        let target = targets[row_index];
        if target < 0.0 || target.fract() != 0.0 || target as usize >= columns {
            return Err(type_error(
                vm,
                "cross_entropy target is out of range for the row",
            ));
        }
        let max = row.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let sum: f64 = row.iter().map(|value| (value - max).exp()).sum();
        total -= row[target as usize] - (max + sum.ln());
    }
    Ok(Value::Float(total / rows as f64))
}

/// `mse(predicted, expected)` -> mean squared error of two equal-length lists.
pub fn mse(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let predicted = number_list(vm, args, 0, "mse")?;
    let expected = number_list(vm, args, 1, "mse")?;
    if predicted.len() != expected.len() || predicted.is_empty() {
        return Err(type_error(
            vm,
            "mse expects two non-empty lists of the same length",
        ));
    }
    let total: f64 = predicted
        .iter()
        .zip(&expected)
        .map(|(a, b)| (a - b) * (a - b))
        .sum();
    Ok(Value::Float(total / predicted.len() as f64))
}

/// `bce(probabilities, targets)` -> mean binary cross entropy.
pub fn bce(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let probabilities = number_list(vm, args, 0, "bce")?;
    let targets = number_list(vm, args, 1, "bce")?;
    if probabilities.len() != targets.len() || probabilities.is_empty() {
        return Err(type_error(
            vm,
            "bce expects two non-empty lists of the same length",
        ));
    }
    const FLOOR: f64 = 1e-7;
    let mut total = 0.0;
    for (probability, target) in probabilities.iter().zip(&targets) {
        let clamped = probability.clamp(FLOOR, 1.0 - FLOOR);
        total -= target * clamped.ln() + (1.0 - target) * (1.0 - clamped).ln();
    }
    Ok(Value::Float(total / probabilities.len() as f64))
}

/// `transpose(values, rows, columns)` -> the same items, column-major.
pub fn transpose(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let values = crate::collections::list_arg(vm, args, 0, "transpose")?;
    let rows = integer(vm, args, 1, "transpose")?;
    let columns = integer(vm, args, 2, "transpose")?;
    if rows < 0 || columns < 0 {
        return Err(type_error(vm, "transpose dimensions must be non-negative"));
    }
    let (rows, columns) = (rows as usize, columns as usize);
    if rows.checked_mul(columns) != Some(values.len()) {
        return Err(type_error(
            vm,
            "transpose shape does not match the list length",
        ));
    }
    let mut out = Vec::with_capacity(values.len());
    for column in 0..columns {
        for row in 0..rows {
            out.push(values[row * columns + column]);
        }
    }
    Ok(vm.alloc_object_value(cortex_vm::Object::List(out)))
}
