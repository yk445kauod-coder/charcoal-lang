//! Minimal neural-network layers built on tensors and reverse-mode autograd.

use cortex_vm::{NativeValue, ObjId, Object, RuntimeError, Tensor, Value, Vm};

use crate::type_error;

fn number(vm: &Vm, value: Value) -> Result<f64, RuntimeError> {
    match value {
        Value::Int(value) => Ok(value as f64),
        Value::Float(value) => Ok(value),
        Value::Obj(id) => match vm.heap_get(id) {
            Object::Decimal(value) => Ok(value.to_f64()),
            _ => Err(type_error(vm, "expected a number")),
        },
        _ => Err(type_error(vm, "expected a number")),
    }
}

fn int_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<usize, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) if *value >= 0 => Ok(*value as usize),
        Some(Value::Float(value)) if *value >= 0.0 => Ok(*value as usize),
        _ => Err(type_error(
            vm,
            &format!("{name} expects a non-negative integer"),
        )),
    }
}

fn list_arg(vm: &Vm, value: Value, name: &str) -> Result<Vec<Value>, RuntimeError> {
    let Value::Obj(id) = value else {
        return Err(type_error(vm, &format!("{name} expects a list")));
    };
    match vm.heap_get(id) {
        Object::List(items) => Ok(items.clone()),
        _ => Err(type_error(vm, &format!("{name} expects a list"))),
    }
}

fn text_at(vm: &Vm, value: Value, name: &str) -> Result<String, RuntimeError> {
    let Value::Obj(id) = value else {
        return Err(type_error(vm, &format!("{name} expects a string")));
    };
    match vm.heap_get(id) {
        Object::Str(text) => Ok(text.clone()),
        _ => Err(type_error(vm, &format!("{name} expects a string"))),
    }
}

fn tensor_at(vm: &Vm, value: Value, name: &str) -> Result<Tensor, RuntimeError> {
    let Value::Obj(id) = value else {
        return Err(type_error(vm, &format!("{name} expects a tensor")));
    };
    match vm.heap_get(id) {
        Object::Native(native) => native
            .downcast_ref::<Tensor>()
            .cloned()
            .ok_or_else(|| type_error(vm, &format!("{name} expects a tensor"))),
        _ => Err(type_error(vm, &format!("{name} expects a tensor"))),
    }
}

fn alloc_tensor(vm: &mut Vm, tensor: Tensor) -> Value {
    vm.alloc_object_value(Object::Native(NativeValue::new("tensor", tensor)))
}

fn list_value(vm: &mut Vm, items: Vec<Value>) -> Value {
    vm.alloc_object_value(Object::List(items))
}

fn set_item(vm: &mut Vm, id: ObjId, index: usize, value: Value) {
    if let Object::List(items) = vm.heap_get_mut(id)
        && index < items.len()
    {
        items[index] = value;
    }
}

fn valid_shape(vm: &Vm, dims: &[usize], name: &str) -> Result<(), RuntimeError> {
    let count = dims
        .iter()
        .try_fold(1usize, |total, dim| total.checked_mul(*dim));
    let bounded = dims.iter().all(|dim| *dim <= 64 * 1024 * 1024);
    match count {
        Some(count) if count <= 64 * 1024 * 1024 && bounded => Ok(()),
        _ => Err(type_error(vm, &format!("{name} dimensions are too large"))),
    }
}

fn random_tensor(shape: Vec<usize>, seed: u64, scale: f64) -> Tensor {
    let count = shape
        .iter()
        .try_fold(1usize, |total, dim| total.checked_mul(*dim))
        .unwrap_or(1)
        .max(1);
    let mut state = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    let mut data = Vec::with_capacity(count);
    for _ in 0..count {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let unit = ((state >> 11) as f64) / ((1u64 << 53) as f64);
        data.push((unit * 2.0 - 1.0) * scale);
    }
    Tensor::new(data, shape, cortex_vm::DType::F64).unwrap_or_else(|_| Tensor::scalar(0.0))
}

fn linear_layer(vm: &mut Vm, input: usize, output: usize, bias: bool, seed: u64) -> Value {
    let scale = 1.0 / (input.max(1) as f64).sqrt();
    let weight = random_tensor(vec![input, output], seed, scale).as_leaf();
    let bias_tensor = if bias {
        Tensor::new(vec![0.0; output], vec![output], cortex_vm::DType::F64)
            .unwrap_or_else(|_| Tensor::scalar(0.0))
            .as_leaf()
    } else {
        Tensor::scalar(0.0).detach()
    };
    let weight = alloc_tensor(vm, weight);
    let bias = if bias {
        alloc_tensor(vm, bias_tensor)
    } else {
        Value::Null
    };
    let name = vm.alloc_string("linear".to_string());
    list_value(
        vm,
        vec![
            name,
            Value::Int(input as i64),
            Value::Int(output as i64),
            weight,
            bias,
            Value::Bool(true),
        ],
    )
}

/// `nn_linear(in, out[, bias][, seed])` builds a trainable linear layer.
pub fn linear(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let input = int_arg(vm, args, 0, "nn_linear")?;
    let output = int_arg(vm, args, 1, "nn_linear")?;
    valid_shape(vm, &[input, output], "nn_linear")?;
    let bias = match args.get(2) {
        Some(Value::Null) | None => true,
        Some(value) => vm.is_truthy(*value),
    };
    let seed = match args.get(3) {
        Some(Value::Int(seed)) => *seed as u64,
        Some(Value::Float(seed)) => *seed as u64,
        _ => 0,
    };
    Ok(linear_layer(vm, input, output, bias, seed))
}

/// `nn_relu()` builds a stateless activation layer.
pub fn relu(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let name = vm.alloc_string("relu".to_string());
    Ok(list_value(vm, vec![name, Value::Bool(true)]))
}

/// `nn_sequential(layers)` composes layers in order.
pub fn sequential(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let layers = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_sequential expects a list"))?;
    list_arg(vm, layers, "nn_sequential")?;
    let name = vm.alloc_string("sequential".to_string());
    Ok(list_value(vm, vec![name, layers, Value::Bool(true)]))
}

/// `nn_layer_norm(dim[, eps])` normalizes the last axis and learns a scale/shift.
pub fn layer_norm(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let dim = int_arg(vm, args, 0, "nn_layer_norm")?;
    valid_shape(vm, &[dim], "nn_layer_norm")?;
    let eps = match args.get(1) {
        Some(Value::Null) | None => 1e-5,
        Some(value) => number(vm, *value)?,
    };
    let weight = Tensor::new(vec![1.0; dim], vec![dim], cortex_vm::DType::F64)
        .unwrap_or_else(|_| Tensor::scalar(1.0))
        .as_leaf();
    let bias = Tensor::new(vec![0.0; dim], vec![dim], cortex_vm::DType::F64)
        .unwrap_or_else(|_| Tensor::scalar(0.0))
        .as_leaf();
    let weight = alloc_tensor(vm, weight);
    let bias = alloc_tensor(vm, bias);
    let name = vm.alloc_string("layer_norm".to_string());
    Ok(list_value(
        vm,
        vec![name, weight, bias, Value::Float(eps), Value::Bool(true)],
    ))
}

/// `nn_embedding(rows, dims[, seed])` builds a lookup table.
pub fn embedding(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let rows = int_arg(vm, args, 0, "nn_embedding")?;
    let dims = int_arg(vm, args, 1, "nn_embedding")?;
    valid_shape(vm, &[rows, dims], "nn_embedding")?;
    let seed = match args.get(2) {
        Some(Value::Int(seed)) => *seed as u64,
        Some(Value::Float(seed)) => *seed as u64,
        _ => 0,
    };
    let table = random_tensor(vec![rows, dims], seed, 0.1).as_leaf();
    let table = alloc_tensor(vm, table);
    let name = vm.alloc_string("embedding".to_string());
    Ok(list_value(
        vm,
        vec![
            name,
            Value::Int(rows as i64),
            Value::Int(dims as i64),
            table,
            Value::Bool(true),
        ],
    ))
}

/// `nn_conv2d(in, out, kernel[, stride][, padding][, seed])` builds a 2D convolution.
pub fn conv2d(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let input = int_arg(vm, args, 0, "nn_conv2d")?;
    let output = int_arg(vm, args, 1, "nn_conv2d")?;
    let kernel = int_arg(vm, args, 2, "nn_conv2d")?;
    valid_shape(vm, &[kernel, kernel, input, output], "nn_conv2d")?;
    let stride = match args.get(3) {
        Some(Value::Null) | None => 1,
        Some(Value::Int(value)) if *value > 0 => *value as usize,
        _ => {
            return Err(type_error(
                vm,
                "nn_conv2d stride must be a positive integer",
            ));
        }
    };
    let padding = match args.get(4) {
        Some(Value::Null) | None => 0,
        Some(Value::Int(value)) if *value >= 0 => *value as usize,
        _ => return Err(type_error(vm, "nn_conv2d padding must be non-negative")),
    };
    let seed = match args.get(5) {
        Some(Value::Int(seed)) => *seed as u64,
        Some(Value::Float(seed)) => *seed as u64,
        _ => 0,
    };
    let scale = 1.0
        / kernel
            .max(1)
            .checked_mul(kernel.max(1))
            .and_then(|value| value.checked_mul(input.max(1)))
            .unwrap_or(1) as f64;
    let weight = random_tensor(vec![kernel, kernel, input, output], seed, scale.sqrt()).as_leaf();
    let bias = Tensor::new(vec![0.0; output], vec![output], cortex_vm::DType::F64)
        .unwrap_or_else(|_| Tensor::scalar(0.0))
        .as_leaf();
    let weight = alloc_tensor(vm, weight);
    let bias = alloc_tensor(vm, bias);
    let name = vm.alloc_string("conv2d".to_string());
    Ok(list_value(
        vm,
        vec![
            name,
            Value::Int(input as i64),
            Value::Int(output as i64),
            Value::Int(kernel as i64),
            Value::Int(stride as i64),
            Value::Int(padding as i64),
            weight,
            bias,
            Value::Bool(true),
        ],
    ))
}

/// `nn_attention(dim[, seed])` builds single-head self-attention.
pub fn attention(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let dim = int_arg(vm, args, 0, "nn_attention")?;
    valid_shape(vm, &[dim, dim], "nn_attention")?;
    let seed = match args.get(1) {
        Some(Value::Int(seed)) => *seed as u64,
        Some(Value::Float(seed)) => *seed as u64,
        _ => 0,
    };
    let scale = 1.0 / (dim.max(1) as f64).sqrt();
    let mut items = vec![
        vm.alloc_string("attention".to_string()),
        Value::Int(dim as i64),
    ];
    for offset in 0..4u64 {
        let weight = random_tensor(vec![dim, dim], seed.wrapping_add(offset), scale).as_leaf();
        let bias = Tensor::new(vec![0.0; dim], vec![dim], cortex_vm::DType::F64)
            .unwrap_or_else(|_| Tensor::scalar(0.0))
            .as_leaf();
        items.push(alloc_tensor(vm, weight));
        items.push(alloc_tensor(vm, bias));
    }
    items.push(Value::Bool(true));
    Ok(list_value(vm, items))
}

fn require_len(vm: &Vm, items: &[Value], needed: usize, name: &str) -> Result<(), RuntimeError> {
    if items.len() < needed {
        return Err(type_error(vm, &format!("invalid {name} layer")));
    }
    Ok(())
}

fn layer_kind(vm: &Vm, items: &[Value]) -> Result<String, RuntimeError> {
    let kind = items
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "invalid layer"))?;
    text_at(vm, kind, "layer")
}

fn parameter_tensors(vm: &Vm, layer: Value, out: &mut Vec<Tensor>) -> Result<(), RuntimeError> {
    let items = list_arg(vm, layer, "layer")?;
    match layer_kind(vm, &items)?.as_str() {
        "linear" => {
            require_len(vm, &items, 5, "linear")?;
            out.push(tensor_at(vm, items[3], "linear weight")?);
            if !matches!(items[4], Value::Null) {
                out.push(tensor_at(vm, items[4], "linear bias")?);
            }
        }
        "layer_norm" => {
            require_len(vm, &items, 3, "layer_norm")?;
            out.push(tensor_at(vm, items[1], "layer_norm weight")?);
            out.push(tensor_at(vm, items[2], "layer_norm bias")?);
        }
        "embedding" => {
            require_len(vm, &items, 4, "embedding")?;
            out.push(tensor_at(vm, items[3], "embedding table")?);
        }
        "conv2d" => {
            require_len(vm, &items, 8, "conv2d")?;
            out.push(tensor_at(vm, items[6], "conv2d weight")?);
            out.push(tensor_at(vm, items[7], "conv2d bias")?);
        }
        "attention" => {
            require_len(vm, &items, 10, "attention")?;
            for item in &items[2..10] {
                out.push(tensor_at(vm, *item, "attention parameter")?);
            }
        }
        "sequential" => {
            require_len(vm, &items, 2, "sequential")?;
            for child in list_arg(vm, items[1], "sequential layers")? {
                parameter_tensors(vm, child, out)?;
            }
        }
        "relu" => {}
        other => return Err(type_error(vm, &format!("unknown layer type '{other}'"))),
    }
    Ok(())
}

/// `nn_parameters(layer)` returns every trainable tensor in order.
pub fn parameters(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let layer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_parameters expects a layer"))?;
    let mut tensors = Vec::new();
    parameter_tensors(vm, layer, &mut tensors)?;
    let values = tensors
        .into_iter()
        .map(|tensor| alloc_tensor(vm, tensor))
        .collect();
    Ok(list_value(vm, values))
}

fn indices_of(vm: &Vm, value: Value) -> Result<Vec<usize>, RuntimeError> {
    match value {
        Value::Obj(id) => match vm.heap_get(id) {
            Object::List(items) => items
                .iter()
                .map(|item| match item {
                    Value::Int(index) if *index >= 0 => Ok(*index as usize),
                    _ => Err(type_error(
                        vm,
                        "embedding indices must be non-negative integers",
                    )),
                })
                .collect(),
            Object::Native(native) => native
                .downcast_ref::<Tensor>()
                .ok_or_else(|| type_error(vm, "embedding indices must be a list or tensor"))
                .and_then(|tensor| {
                    tensor
                        .data()
                        .iter()
                        .map(|value| {
                            if *value < 0.0 {
                                Err(type_error(vm, "embedding indices must be non-negative"))
                            } else {
                                Ok(*value as usize)
                            }
                        })
                        .collect()
                }),
            _ => Err(type_error(vm, "embedding indices must be a list or tensor")),
        },
        _ => Err(type_error(vm, "embedding indices must be a list or tensor")),
    }
}

fn layer_norm_forward(
    vm: &Vm,
    x: &Tensor,
    weight: &Tensor,
    bias: &Tensor,
    eps: f64,
) -> Result<Tensor, RuntimeError> {
    let axis = x
        .ndim()
        .checked_sub(1)
        .ok_or_else(|| type_error(vm, "layer_norm expects at least one dimension"))?;
    let mut keep = x.shape()[..axis].to_vec();
    keep.push(1);
    let dims: Vec<isize> = keep.iter().map(|dim| *dim as isize).collect();
    let mean = x
        .sum(Some(axis))
        .and_then(|value| value.reshape(&dims))
        .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في LayerNorm"))?;
    let centered = x
        .broadcast_binary(&mean, "sub")
        .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في LayerNorm"))?;
    let variance = centered
        .broadcast_binary(&centered, "mul")
        .and_then(|value| value.sum(Some(axis)))
        .and_then(|value| value.reshape(&dims))
        .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في LayerNorm"))?;
    let denominator = variance
        .broadcast_binary(&Tensor::scalar(eps), "add")
        .and_then(|value| value.broadcast_binary(&Tensor::scalar(0.5), "pow"))
        .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في LayerNorm"))?;
    centered
        .broadcast_binary(&denominator, "div")
        .and_then(|value| value.broadcast_binary(weight, "mul"))
        .and_then(|value| value.broadcast_binary(bias, "add"))
        .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في LayerNorm"))
}

fn attention_forward(vm: &Vm, items: &[Value], x: &Tensor) -> Result<Tensor, RuntimeError> {
    require_len(vm, items, 10, "attention")?;
    let dim = match items.get(1) {
        Some(Value::Int(dim)) => *dim as f64,
        _ => return Err(type_error(vm, "invalid attention layer")),
    };
    let mut parameters = Vec::with_capacity(8);
    for item in &items[2..10] {
        parameters.push(tensor_at(vm, *item, "attention")?);
    }
    let q = x
        .matmul(&parameters[0])
        .and_then(|value| value.broadcast_binary(&parameters[1], "add"));
    let k = x
        .matmul(&parameters[2])
        .and_then(|value| value.broadcast_binary(&parameters[3], "add"));
    let v = x
        .matmul(&parameters[4])
        .and_then(|value| value.broadcast_binary(&parameters[5], "add"));
    let q = q.map_err(|message| vm.runtime_error("CTX302", message, "خطأ في Attention"))?;
    let k = k.map_err(|message| vm.runtime_error("CTX302", message, "خطأ في Attention"))?;
    let v = v.map_err(|message| vm.runtime_error("CTX302", message, "خطأ في Attention"))?;
    let scores = q
        .matmul(&k.transpose())
        .and_then(|value| value.broadcast_binary(&Tensor::scalar(dim.sqrt().recip()), "mul"))
        .and_then(|value| value.softmax(value.ndim().saturating_sub(1)))
        .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في Attention"))?;
    scores
        .matmul(&v)
        .and_then(|value| value.matmul(&parameters[6]))
        .and_then(|value| value.broadcast_binary(&parameters[7], "add"))
        .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في Attention"))
}

/// `nn_forward(layer, x)` applies a layer to a tensor.
pub fn forward(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let layer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_forward expects a layer"))?;
    let input = args
        .get(1)
        .copied()
        .ok_or_else(|| type_error(vm, "nn_forward expects a tensor"))?;
    let items = list_arg(vm, layer, "layer")?;
    let kind = layer_kind(vm, &items)?;
    let x = if kind == "embedding" {
        None
    } else {
        Some(tensor_at(vm, input, "nn_forward")?)
    };
    let result = match kind.as_str() {
        "linear" => {
            require_len(vm, &items, 5, "linear")?;
            let x = x.expect("linear input");
            let weight = tensor_at(vm, items[3], "linear weight")?;
            let mut value = x
                .matmul(&weight)
                .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في Linear"))?;
            if !matches!(items[4], Value::Null) {
                let bias = tensor_at(vm, items[4], "linear bias")?;
                value = value
                    .broadcast_binary(&bias, "add")
                    .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في Linear"))?;
            }
            value
        }
        "relu" => x.expect("relu input").relu(),
        "layer_norm" => {
            require_len(vm, &items, 3, "layer_norm")?;
            let x = x.expect("layer_norm input");
            let weight = tensor_at(vm, items[1], "layer_norm weight")?;
            let bias = tensor_at(vm, items[2], "layer_norm bias")?;
            let eps = match items.get(3) {
                Some(Value::Float(eps)) => *eps,
                _ => 1e-5,
            };
            layer_norm_forward(vm, &x, &weight, &bias, eps)?
        }
        "conv2d" => {
            require_len(vm, &items, 8, "conv2d")?;
            let x = x.expect("conv2d input");
            let weight = tensor_at(vm, items[6], "conv2d weight")?;
            let bias = tensor_at(vm, items[7], "conv2d bias")?;
            let stride = match items.get(4) {
                Some(Value::Int(value)) => *value as usize,
                _ => 1,
            };
            let padding = match items.get(5) {
                Some(Value::Int(value)) => *value as usize,
                _ => 0,
            };
            x.conv2d(&weight, Some(&bias), stride, padding)
                .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في Conv2d"))?
        }
        "embedding" => {
            require_len(vm, &items, 4, "embedding")?;
            let table = tensor_at(vm, items[3], "embedding table")?;
            let indices = indices_of(vm, input)?;
            table
                .gather_rows(&indices)
                .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في Embedding"))?
        }
        "attention" => attention_forward(vm, &items, &x.expect("attention input"))?,
        "sequential" => {
            require_len(vm, &items, 2, "sequential")?;
            let mut value = x.expect("sequential input");
            for child in list_arg(vm, items[1], "sequential layers")? {
                let input = alloc_tensor(vm, value);
                let output = forward(vm, &[child, input])?;
                value = tensor_at(vm, output, "nn_forward")?;
            }
            value
        }
        other => return Err(type_error(vm, &format!("unknown layer type '{other}'"))),
    };
    Ok(alloc_tensor(vm, result))
}

fn updated_parameter(
    vm: &Vm,
    old: &Tensor,
    grad: &Tensor,
    lr: f64,
) -> Result<Tensor, RuntimeError> {
    let step = grad
        .broadcast_binary(&Tensor::scalar(lr), "mul")
        .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في تحديث الأوزان"))?;
    old.broadcast_binary(&step, "sub")
        .map(|value| value.detach().as_leaf())
        .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في تحديث الأوزان"))
}

fn update_layer(
    vm: &mut Vm,
    layer: Value,
    grads: &[Value],
    cursor: &mut usize,
    lr: f64,
    scale: f64,
) -> Result<(), RuntimeError> {
    let Value::Obj(id) = layer else {
        return Err(type_error(vm, "nn_apply_grad expects layers"));
    };
    let items = list_arg(vm, layer, "layer")?;
    let kind = layer_kind(vm, &items)?;
    let needed = match kind.as_str() {
        "linear" => 5,
        "layer_norm" => 3,
        "embedding" => 4,
        "conv2d" => 8,
        "attention" => 10,
        "sequential" => 2,
        _ => 0,
    };
    if needed > 0 {
        require_len(vm, &items, needed, &kind)?;
    }
    let mut update = |index: usize| -> Result<(), RuntimeError> {
        let old = tensor_at(vm, items[index], "parameter")?;
        let grad = tensor_at(
            vm,
            *grads
                .get(*cursor)
                .ok_or_else(|| type_error(vm, "nn_apply_grad needs one gradient per parameter"))?,
            "gradient",
        )?;
        *cursor += 1;
        let grad = if scale == 1.0 {
            grad
        } else {
            grad.broadcast_binary(&Tensor::scalar(scale), "mul")
                .map_err(|message| type_error(vm, &message))?
        };
        let next = updated_parameter(vm, &old, &grad, lr)?;
        let value = alloc_tensor(vm, next);
        set_item(vm, id, index, value);
        Ok(())
    };
    match kind.as_str() {
        "linear" => {
            update(3)?;
            if !matches!(items[4], Value::Null) {
                update(4)?;
            }
        }
        "layer_norm" => {
            update(1)?;
            update(2)?;
        }
        "embedding" => {
            update(3)?;
        }
        "conv2d" => {
            update(6)?;
            update(7)?;
        }
        "attention" => {
            for index in 2..10 {
                update(index)?;
            }
        }
        "sequential" => {
            for child in list_arg(vm, items[1], "sequential layers")? {
                update_layer(vm, child, grads, cursor, lr, scale)?;
            }
        }
        "relu" => {}
        other => return Err(type_error(vm, &format!("unknown layer type '{other}'"))),
    }
    Ok(())
}

/// `nn_apply_grad(layer, grads, lr)` applies one SGD step in place.
pub fn apply_grad(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let layer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_apply_grad expects a layer"))?;
    let grads = list_arg(
        vm,
        args.get(1)
            .copied()
            .ok_or_else(|| type_error(vm, "nn_apply_grad expects gradients"))?,
        "nn_apply_grad",
    )?;
    let lr = number(
        vm,
        args.get(2)
            .copied()
            .ok_or_else(|| type_error(vm, "nn_apply_grad expects a learning rate"))?,
    )?;
    let max_norm = match args.get(3) {
        Some(Value::Null) | None => 0.0,
        Some(Value::Int(value)) => *value as f64,
        Some(Value::Float(value)) => *value,
        _ => return Err(type_error(vm, "nn_apply_grad max_norm must be a number")),
    };
    if max_norm < 0.0 {
        return Err(type_error(
            vm,
            "nn_apply_grad max_norm must be non-negative",
        ));
    }
    let mut total = 0.0;
    for value in &grads {
        let grad = tensor_at(vm, *value, "nn_apply_grad")?;
        total += grad.data().iter().map(|value| value * value).sum::<f64>();
    }
    let norm = total.sqrt();
    let scale = if max_norm > 0.0 && norm > max_norm {
        max_norm / norm
    } else {
        1.0
    };
    let mut cursor = 0;
    update_layer(vm, layer, &grads, &mut cursor, lr, scale)?;
    Ok(layer)
}

fn set_training(vm: &mut Vm, layer: Value, training: bool) -> Result<(), RuntimeError> {
    let Value::Obj(id) = layer else {
        return Ok(());
    };
    let items = list_arg(vm, layer, "layer")?;
    let kind = layer_kind(vm, &items)?;
    let (index, needed) = match kind.as_str() {
        "linear" => (5, 6),
        "relu" => (1, 2),
        "layer_norm" => (4, 5),
        "embedding" => (4, 5),
        "conv2d" => (8, 9),
        "attention" => (10, 11),
        "sequential" => (2, 3),
        _ => return Ok(()),
    };
    require_len(vm, &items, needed, &kind)?;
    set_item(vm, id, index, Value::Bool(training));
    if kind == "sequential" {
        for child in list_arg(vm, items[1], "sequential layers")? {
            set_training(vm, child, training)?;
        }
    }
    Ok(())
}

/// `nn_train(layer)` marks a layer as training.
pub fn train(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let layer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_train expects a layer"))?;
    set_training(vm, layer, true)?;
    Ok(layer)
}

/// `nn_eval(layer)` marks a layer as evaluation.
pub fn eval(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let layer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_eval expects a layer"))?;
    set_training(vm, layer, false)?;
    Ok(layer)
}
