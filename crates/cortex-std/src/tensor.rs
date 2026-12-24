//! Tensor natives: construction, shape inspection and shape-changing helpers.

use cortex_vm::{DType, NativeValue, Object, RuntimeError, Tensor, Value, Vm};

use crate::math::next_random;
use crate::{text_arg, type_error};

const MAX_POOL_PARAM: usize = 4096;
const MAX_TENSOR_ELEMENTS: usize = 64 * 1024 * 1024;

fn tensor_error(vm: &Vm, message: impl Into<String>) -> RuntimeError {
    vm.runtime_error("CTX302", message.into(), "خطأ في Tensor")
}

fn tensor_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<Tensor, RuntimeError> {
    let Some(Value::Obj(id)) = args.get(index) else {
        return Err(type_error(vm, &format!("{name} expects a tensor")));
    };
    match vm.heap_get(*id) {
        Object::Native(native) => native
            .downcast_ref::<Tensor>()
            .cloned()
            .ok_or_else(|| type_error(vm, &format!("{name} expects a tensor"))),
        _ => Err(type_error(vm, &format!("{name} expects a tensor"))),
    }
}

fn number(vm: &Vm, value: Value) -> Result<f64, RuntimeError> {
    match value {
        Value::Int(value) => Ok(value as f64),
        Value::Float(value) => Ok(value),
        Value::Obj(id) => match vm.heap_get(id) {
            Object::Decimal(value) => Ok(value.to_f64()),
            _ => Err(type_error(vm, "tensor values must be numbers")),
        },
        _ => Err(type_error(vm, "tensor values must be numbers")),
    }
}

fn flatten(vm: &Vm, value: Value, data: &mut Vec<f64>) -> Result<Vec<usize>, RuntimeError> {
    let Value::Obj(id) = value else {
        data.push(number(vm, value)?);
        return Ok(Vec::new());
    };
    let Object::List(items) = vm.heap_get(id) else {
        data.push(number(vm, value)?);
        return Ok(Vec::new());
    };
    let mut child = None;
    for item in items {
        let shape = flatten(vm, *item, data)?;
        match &child {
            Some(expected) if expected != &shape => {
                return Err(tensor_error(vm, "tensor lists must be rectangular"));
            }
            None => child = Some(shape),
            _ => {}
        }
    }
    let mut shape = vec![items.len()];
    shape.extend(child.unwrap_or_default());
    Ok(shape)
}

fn shape_arg(vm: &Vm, value: Value, name: &str) -> Result<Vec<isize>, RuntimeError> {
    let Value::Obj(id) = value else {
        return Err(type_error(vm, &format!("{name} shape must be a list")));
    };
    let Object::List(items) = vm.heap_get(id) else {
        return Err(type_error(vm, &format!("{name} shape must be a list")));
    };
    items
        .iter()
        .map(|item| match item {
            Value::Int(value) => Ok(*value as isize),
            _ => Err(type_error(
                vm,
                &format!("{name} shape must contain integers"),
            )),
        })
        .collect()
}

fn dtype_arg(vm: &Vm, value: Value) -> Result<DType, RuntimeError> {
    let name = text_arg(vm, &[value], 0, "tensor dtype")?;
    DType::parse(&name).ok_or_else(|| {
        tensor_error(
            vm,
            format!("unknown tensor dtype '{name}'; use bf16, f32, f64 or i64"),
        )
    })
}

fn number_value(value: f64, dtype: DType) -> Value {
    if dtype == DType::I64 {
        Value::Int(value as i64)
    } else {
        Value::Float(value)
    }
}

fn to_list(vm: &mut Vm, tensor: &Tensor, offset: usize, depth: usize) -> Value {
    if depth == tensor.ndim() {
        return number_value(tensor.data()[offset], tensor.dtype());
    }
    let stride: usize = tensor.shape()[depth + 1..].iter().product();
    let items = (0..tensor.shape()[depth])
        .map(|index| to_list(vm, tensor, offset + index * stride, depth + 1))
        .collect();
    vm.alloc_object_value(Object::List(items))
}

fn alloc(vm: &mut Vm, tensor: Tensor) -> Value {
    vm.alloc_object_value(Object::Native(NativeValue::new("tensor", tensor)))
}

/// `tensor(list[, shape][, dtype])` builds a dense tensor from nested lists.
pub fn tensor(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let source = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "tensor expects a value"))?;
    let mut result = if let Some(existing) = match source {
        Value::Obj(id) => match vm.heap_get(id) {
            Object::Native(native) => native.downcast_ref::<Tensor>().cloned(),
            _ => None,
        },
        _ => None,
    } {
        existing
    } else {
        let mut data = Vec::new();
        let shape = flatten(vm, source, &mut data)?;
        Tensor::new(data, shape, DType::F64).map_err(|message| tensor_error(vm, message))?
    };
    if let Some(value) = args.get(1)
        && !matches!(value, Value::Null)
    {
        let dims = shape_arg(vm, *value, "tensor")?;
        result = result
            .reshape(&dims)
            .map_err(|message| tensor_error(vm, message))?;
    }
    if let Some(value) = args.get(2)
        && !matches!(value, Value::Null)
    {
        result = result.with_dtype(dtype_arg(vm, *value)?);
    }
    if let Some(value) = args.get(3)
        && vm.is_truthy(*value)
    {
        result = result.as_leaf();
    }
    Ok(alloc(vm, result))
}

/// `tensor_requires_grad(value)` reports whether a graph is attached.
pub fn requires_grad(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_requires_grad")?;
    Ok(Value::Bool(tensor.requires_grad()))
}

/// `tensor_detach(value)` drops the autograd graph.
pub fn detach(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_detach")?;
    Ok(alloc(vm, tensor.detach()))
}

/// `tensor_grad(loss, target)` returns d(loss)/d(target).
pub fn grad(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let loss = tensor_arg(vm, args, 0, "tensor_grad")?;
    let target = tensor_arg(vm, args, 1, "tensor_grad")?;
    let gradient = loss.grad(&target).ok_or_else(|| {
        tensor_error(
            vm,
            "tensor_grad found no path; build both tensors with requires_grad=true",
        )
    })?;
    Ok(alloc(vm, gradient))
}

/// `tensor_shape(value)` returns the dimensions as a list of integers.
pub fn shape(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_shape")?;
    let items = tensor
        .shape()
        .iter()
        .map(|dim| Value::Int(*dim as i64))
        .collect();
    Ok(vm.alloc_object_value(Object::List(items)))
}

/// `tensor_ndim(value)` returns the number of axes.
pub fn ndim(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_ndim")?;
    Ok(Value::Int(tensor.ndim() as i64))
}

/// `tensor_dtype(value)` returns `"bf16"`, `"f32"`, `"f64"` or `"i64"`.
pub fn dtype(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_dtype")?;
    Ok(vm.alloc_string(tensor.dtype().name().to_string()))
}

/// `tensor_to_list(value)` converts back to nested lists.
pub fn to_list_native(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_to_list")?;
    Ok(to_list(vm, &tensor, 0, 0))
}

/// `tensor_reshape(value, shape)` returns a reshaped copy.
pub fn reshape(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_reshape")?;
    let dims = shape_arg(
        vm,
        args.get(1).copied().unwrap_or(Value::Null),
        "tensor_reshape",
    )?;
    let reshaped = tensor
        .reshape(&dims)
        .map_err(|message| tensor_error(vm, message))?;
    Ok(alloc(vm, reshaped))
}

/// `tensor_transpose(value[, axes])` reverses or permutes axes.
pub fn transpose(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_transpose")?;
    let result = match args.get(1) {
        Some(Value::Null) | None => tensor.transpose(),
        Some(value) => {
            let axes = shape_arg(vm, *value, "tensor_transpose")?
                .into_iter()
                .map(|axis| {
                    usize::try_from(axis)
                        .map_err(|_| tensor_error(vm, "tensor_transpose axes must be non-negative"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            tensor
                .permute(&axes)
                .map_err(|message| tensor_error(vm, message))?
        }
    };
    Ok(alloc(vm, result))
}

/// `tensor_matmul(left, right)` multiplies matrices or vectors.
pub fn matmul(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let left = tensor_arg(vm, args, 0, "tensor_matmul")?;
    let right = tensor_arg(vm, args, 1, "tensor_matmul")?;
    let result = left
        .matmul(&right)
        .map_err(|message| tensor_error(vm, message))?;
    Ok(alloc(vm, result))
}

/// `tensor_relu(value)` clamps negatives to zero.
pub fn relu(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_relu")?;
    Ok(alloc(vm, tensor.relu()))
}

/// `tensor_sum(value[, axis])` reduces all elements or one axis.
pub fn sum(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_sum")?;
    let axis = match args.get(1) {
        Some(Value::Null) | None => None,
        Some(Value::Int(axis)) => usize::try_from(*axis)
            .map_err(|_| tensor_error(vm, "tensor_sum axis is negative"))?
            .into(),
        Some(_) => return Err(type_error(vm, "tensor_sum axis must be an integer")),
    };
    let result = tensor
        .sum(axis)
        .map_err(|message| tensor_error(vm, message))?;
    Ok(alloc(vm, result))
}

/// `tensor_astype(value, dtype)` converts the stored element type.
pub fn astype(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_astype")?;
    let dtype = dtype_arg(
        vm,
        args.get(1)
            .copied()
            .ok_or_else(|| type_error(vm, "tensor_astype expects a dtype"))?,
    )?;
    Ok(alloc(vm, tensor.with_dtype(dtype)))
}

/// `tensor_conv2d(input, weight[, bias][, stride][, padding])` runs a 2D convolution.
pub fn conv2d(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let input = tensor_arg(vm, args, 0, "tensor_conv2d")?;
    let weight = tensor_arg(vm, args, 1, "tensor_conv2d")?;
    let bias = match args.get(2) {
        Some(Value::Null) | None => None,
        Some(_) => Some(tensor_arg(vm, args, 2, "tensor_conv2d")?),
    };
    let stride = match args.get(3) {
        Some(Value::Int(value)) if *value > 0 => *value as usize,
        Some(Value::Null) | None => 1,
        _ => {
            return Err(type_error(
                vm,
                "tensor_conv2d stride must be a positive integer",
            ));
        }
    };
    let padding = match args.get(4) {
        Some(Value::Int(value)) if *value >= 0 => *value as usize,
        Some(Value::Null) | None => 0,
        _ => {
            return Err(type_error(
                vm,
                "tensor_conv2d padding must be a non-negative integer",
            ));
        }
    };
    let result = input
        .conv2d(&weight, bias.as_ref(), stride, padding)
        .map_err(|message| tensor_error(vm, message))?;
    Ok(alloc(vm, result))
}

fn number_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<f64, RuntimeError> {
    args.get(index)
        .copied()
        .ok_or_else(|| type_error(vm, &format!("{name} expects a number")))
        .and_then(|value| number(vm, value))
}

fn positive_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<usize, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) if *value > 0 => usize::try_from(*value)
            .ok()
            .filter(|value| *value <= MAX_POOL_PARAM)
            .ok_or_else(|| type_error(vm, &format!("{name} must be at most {MAX_POOL_PARAM}"))),
        Some(Value::Null) | None => Ok(1),
        _ => Err(type_error(
            vm,
            &format!("{name} must be a positive integer"),
        )),
    }
}

fn padding_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<usize, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) if *value >= 0 => usize::try_from(*value)
            .ok()
            .filter(|value| *value <= MAX_POOL_PARAM)
            .ok_or_else(|| type_error(vm, &format!("{name} must be at most {MAX_POOL_PARAM}"))),
        Some(Value::Null) | None => Ok(0),
        _ => Err(type_error(
            vm,
            &format!("{name} must be a non-negative integer"),
        )),
    }
}

fn bool_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<bool, RuntimeError> {
    match args.get(index) {
        Some(Value::Bool(value)) => Ok(*value),
        Some(Value::Null) | None => Ok(false),
        _ => Err(type_error(vm, &format!("{name} must be a boolean"))),
    }
}

fn as_tensor(vm: &Vm, value: Value, _name: &str) -> Result<Tensor, RuntimeError> {
    if let Value::Obj(id) = value
        && let Object::Native(native) = vm.heap_get(id)
        && let Some(tensor) = native.downcast_ref::<Tensor>()
    {
        return Ok(tensor.clone());
    }
    let mut data = Vec::new();
    let shape = flatten(vm, value, &mut data)?;
    Tensor::new(data, shape, DType::F64).map_err(|message| tensor_error(vm, message))
}

/// `tensor_sigmoid(value)` applies the logistic function.
pub fn sigmoid(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_sigmoid")?;
    Ok(alloc(vm, tensor.sigmoid()))
}

/// `tensor_tanh(value)` applies the hyperbolic tangent.
pub fn tanh(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_tanh")?;
    Ok(alloc(vm, tensor.tanh()))
}

/// `tensor_gelu(value)` applies the tanh approximation of GELU.
pub fn gelu(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_gelu")?;
    Ok(alloc(vm, tensor.gelu()))
}

/// `tensor_silu(value)` applies `x * sigmoid(x)`.
pub fn silu(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_silu")?;
    Ok(alloc(vm, tensor.silu()))
}

/// `tensor_max_pool2d(input[, kernel][, stride][, padding])` pools `[H, W, C]`.
pub fn max_pool2d(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_max_pool2d")?;
    let kernel = positive_arg(vm, args, 1, "tensor_max_pool2d kernel")?;
    let stride = positive_arg(vm, args, 2, "tensor_max_pool2d stride")?;
    let padding = padding_arg(vm, args, 3, "tensor_max_pool2d padding")?;
    let result = tensor
        .max_pool2d(kernel, stride, padding)
        .map_err(|message| tensor_error(vm, message))?;
    Ok(alloc(vm, result))
}

/// `tensor_avg_pool2d(input[, kernel][, stride][, padding])` pools `[H, W, C]`.
pub fn avg_pool2d(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_avg_pool2d")?;
    let kernel = positive_arg(vm, args, 1, "tensor_avg_pool2d kernel")?;
    let stride = positive_arg(vm, args, 2, "tensor_avg_pool2d stride")?;
    let padding = padding_arg(vm, args, 3, "tensor_avg_pool2d padding")?;
    let result = tensor
        .avg_pool2d(kernel, stride, padding)
        .map_err(|message| tensor_error(vm, message))?;
    Ok(alloc(vm, result))
}

/// `tensor_dropout(value, probability[, training])` zeroes elements in training.
pub fn dropout(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_dropout")?;
    let probability = number_arg(vm, args, 1, "tensor_dropout")?;
    if !(0.0..1.0).contains(&probability) {
        return Err(type_error(
            vm,
            "tensor_dropout probability must be in [0, 1)",
        ));
    }
    let training = bool_arg(vm, args, 2, "tensor_dropout training")?;
    if !training || probability == 0.0 {
        return Ok(alloc(vm, tensor));
    }
    let keep = 1.0 - probability;
    let mask: Vec<f64> = tensor
        .data()
        .iter()
        .map(|_| {
            let draw = (next_random(vm) >> 11) as f64 / (1u64 << 53) as f64;
            if draw < probability { 0.0 } else { 1.0 / keep }
        })
        .collect();
    let mask = Tensor::new(mask, tensor.shape().to_vec(), tensor.dtype())
        .map_err(|message| tensor_error(vm, message))?;
    let result = tensor
        .broadcast_binary(&mask, "mul")
        .map_err(|message| tensor_error(vm, message))?;
    Ok(alloc(vm, result))
}

/// `tensor_masked_fill(value, mask, fill)` fills positions where mask is non-zero.
pub fn masked_fill(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_masked_fill")?;
    let mask = as_tensor(
        vm,
        args.get(1)
            .copied()
            .ok_or_else(|| type_error(vm, "tensor_masked_fill expects a mask"))?,
        "tensor_masked_fill",
    )?;
    if mask.shape() != tensor.shape() {
        return Err(tensor_error(vm, "tensor_masked_fill mask shape must match"));
    }
    let fill = number_arg(vm, args, 2, "tensor_masked_fill")?;
    let mask = mask.with_dtype(tensor.dtype());
    let keep = Tensor::scalar(1.0)
        .broadcast_binary(&mask, "sub")
        .map_err(|message| tensor_error(vm, message))?;
    let left = tensor
        .broadcast_binary(&keep, "mul")
        .map_err(|message| tensor_error(vm, message))?;
    let right = mask
        .broadcast_binary(&Tensor::scalar(fill), "mul")
        .map_err(|message| tensor_error(vm, message))?;
    let result = left
        .broadcast_binary(&right, "add")
        .map_err(|message| tensor_error(vm, message))?;
    Ok(alloc(vm, result))
}

/// `tensor_one_hot(indices, classes)` builds a `[N, classes]` float tensor.
pub fn one_hot(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let indices = as_tensor(
        vm,
        args.first()
            .copied()
            .ok_or_else(|| type_error(vm, "tensor_one_hot expects indices"))?,
        "tensor_one_hot",
    )?;
    let classes = match args.get(1) {
        Some(Value::Int(value)) if *value > 0 => *value as usize,
        _ => return Err(type_error(vm, "tensor_one_hot classes must be positive")),
    };
    let count = indices.numel();
    let total = count
        .checked_mul(classes)
        .filter(|total| *total <= MAX_TENSOR_ELEMENTS)
        .ok_or_else(|| tensor_error(vm, "tensor_one_hot output is too large"))?;
    let mut data = vec![0.0; total];
    for (row, value) in indices.data().iter().enumerate() {
        let index = *value as isize;
        if index < 0 || index as usize >= classes {
            return Err(tensor_error(vm, "tensor_one_hot index is out of range"));
        }
        data[row * classes + index as usize] = 1.0;
    }
    let result = Tensor::new(data, vec![count, classes], DType::F64)
        .map_err(|message| tensor_error(vm, message))?;
    Ok(alloc(vm, result))
}

/// `tensor_scaled_dot_product_attention(q, k, v[, mask][, causal])`.
pub fn scaled_dot_product_attention(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let q = tensor_arg(vm, args, 0, "tensor_attention")?;
    let k = tensor_arg(vm, args, 1, "tensor_attention")?;
    let v = tensor_arg(vm, args, 2, "tensor_attention")?;
    if q.ndim() != 2 || k.ndim() != 2 || v.ndim() != 2 {
        return Err(tensor_error(vm, "tensor_attention expects [T, D] tensors"));
    }
    let (rows, depth) = (q.shape()[0], q.shape()[1]);
    if depth == 0 {
        return Err(tensor_error(vm, "tensor_attention depth must be positive"));
    }
    if k.shape()[1] != depth || k.shape()[0] != v.shape()[0] {
        return Err(tensor_error(
            vm,
            "tensor_attention expects q [Tq, D], k [Tk, D] and v [Tk, Dv]",
        ));
    }
    let columns = k.shape()[0];
    rows.checked_mul(columns)
        .filter(|count| *count <= MAX_TENSOR_ELEMENTS)
        .ok_or_else(|| tensor_error(vm, "tensor_attention scores are too large"))?;
    let mut scores = q
        .matmul(&k.transpose())
        .map_err(|message| tensor_error(vm, message))?;
    let scale = 1.0 / (depth as f64).sqrt();
    scores = scores
        .broadcast_binary(&Tensor::scalar(scale), "mul")
        .map_err(|message| tensor_error(vm, message))?;
    let causal = bool_arg(vm, args, 4, "tensor_attention causal")?;
    if let Some(Value::Null) | None = args.get(3) {
        if causal {
            let mut mask = Vec::with_capacity(rows * columns);
            for row in 0..rows {
                for column in 0..columns {
                    mask.push(if column <= row { 0.0 } else { -1e30 });
                }
            }
            let mask = Tensor::new(mask, vec![rows, columns], DType::F64)
                .map_err(|message| tensor_error(vm, message))?;
            scores = scores
                .broadcast_binary(&mask, "add")
                .map_err(|message| tensor_error(vm, message))?;
        }
    } else {
        let mask = as_tensor(vm, args[3], "tensor_attention")?;
        scores = scores
            .broadcast_binary(&mask, "add")
            .map_err(|message| tensor_error(vm, message))?;
    }
    let probabilities = scores
        .softmax(1)
        .map_err(|message| tensor_error(vm, message))?;
    let result = probabilities
        .matmul(&v)
        .map_err(|message| tensor_error(vm, message))?;
    Ok(alloc(vm, result))
}

/// `tensor_get(value, indices)` reads one scalar or a sub-tensor.
pub fn get(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tensor = tensor_arg(vm, args, 0, "tensor_get")?;
    let mut indices = Vec::new();
    match args.get(1) {
        Some(Value::Int(value)) => indices.push(*value as isize),
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::List(items) => {
                for item in items {
                    match item {
                        Value::Int(value) => indices.push(*value as isize),
                        _ => return Err(type_error(vm, "tensor_get indices must be integers")),
                    }
                }
            }
            _ => return Err(type_error(vm, "tensor_get indices must be integers")),
        },
        _ => return Err(type_error(vm, "tensor_get expects indices")),
    }
    let result = tensor
        .get(&indices)
        .map_err(|message| vm.runtime_error("CTX304", message, "فهرس Tensor غير صالح"))?;
    if let Some(value) = result.scalar_value() {
        return Ok(number_value(value, result.dtype()));
    }
    Ok(alloc(vm, result))
}
