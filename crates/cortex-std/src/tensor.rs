//! Tensor natives: construction, shape inspection and shape-changing helpers.

use cortex_vm::{DType, NativeValue, Object, RuntimeError, Tensor, Value, Vm};

use crate::{text_arg, type_error};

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
            format!("unknown tensor dtype '{name}'; use f32, f64 or i64"),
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
