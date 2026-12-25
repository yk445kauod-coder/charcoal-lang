//! Minimal neural-network layers built on tensors and reverse-mode autograd.

use cortex_vm::{DType, DictValue, NativeValue, ObjId, Object, RuntimeError, Tensor, Value, Vm};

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

fn signed_int_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<i64, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value),
        Some(Value::Float(value)) if value.fract() == 0.0 => Ok(*value as i64),
        _ => Err(type_error(vm, &format!("{name} expects an integer"))),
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

fn dict_arg(vm: &Vm, value: Value, name: &str) -> Result<ObjId, RuntimeError> {
    let Value::Obj(id) = value else {
        return Err(type_error(vm, &format!("{name} expects a dictionary")));
    };
    if matches!(vm.heap_get(id), Object::Dict(_)) {
        Ok(id)
    } else {
        Err(type_error(vm, &format!("{name} expects a dictionary")))
    }
}

fn optional_number(vm: &Vm, value: Option<Value>, default: f64) -> Result<f64, RuntimeError> {
    match value {
        None | Some(Value::Null) => Ok(default),
        Some(value) => number(vm, value),
    }
}

fn tensor_ref(vm: &Vm, value: Value) -> Option<&Tensor> {
    let Value::Obj(id) = value else {
        return None;
    };
    match vm.heap_get(id) {
        Object::Native(native) => native.downcast_ref::<Tensor>(),
        _ => None,
    }
}

fn zeros_like(tensor: &Tensor) -> Tensor {
    Tensor::new(
        vec![0.0; tensor.numel()],
        tensor.shape().to_vec(),
        tensor.dtype(),
    )
    .expect("zeros_like reuses a valid tensor shape")
}

/// Returns the state list stored under `key`, creating a zeroed list of tensors
/// shaped like `params` when the key is missing. A present value that is not a
/// matching list is an error rather than a silent reset.
fn state_list(
    vm: &mut Vm,
    state: ObjId,
    key: &str,
    params: &[Tensor],
) -> Result<ObjId, RuntimeError> {
    let key_value = vm.alloc_string(key.to_string());
    if let Some(value) = vm.dict_get(state, key_value) {
        let Value::Obj(id) = value else {
            return Err(type_error(
                vm,
                &format!(
                    "optimizer state '{key}' must be a list of tensors; start from an empty dict to reinitialise"
                ),
            ));
        };
        let matches = match vm.heap_get(id) {
            Object::List(items) => {
                items.len() == params.len()
                    && items.iter().zip(params).all(|(item, param)| {
                        tensor_ref(vm, *item).is_some_and(|t| t.shape() == param.shape())
                    })
            }
            _ => false,
        };
        if matches {
            return Ok(id);
        }
        return Err(type_error(
            vm,
            &format!(
                "optimizer state '{key}' does not match the model; start from an empty dict to reinitialise"
            ),
        ));
    }
    let zeros: Vec<Value> = params
        .iter()
        .map(|param| alloc_tensor(vm, zeros_like(param)))
        .collect();
    let list = list_value(vm, zeros);
    let Value::Obj(id) = list else {
        unreachable!("list_value always allocates an object")
    };
    vm.dict_set(state, key_value, list);
    Ok(id)
}

fn combine(vm: &Vm, left: &Tensor, right: &Tensor, op: &str) -> Result<Tensor, RuntimeError> {
    left.broadcast_binary(right, op)
        .map_err(|message| vm.runtime_error("CTX302", message, "خطأ في المحسّن"))
}

fn scale_tensor(vm: &Vm, tensor: &Tensor, factor: f64) -> Result<Tensor, RuntimeError> {
    combine(vm, tensor, &Tensor::scalar(factor), "mul")
}

fn optimizer_params(
    vm: &Vm,
    layer: Value,
    grads: Value,
    name: &str,
) -> Result<(Vec<Tensor>, Vec<Value>), RuntimeError> {
    let mut params = Vec::new();
    parameter_tensors(vm, layer, &mut params)?;
    let grad_values = list_arg(vm, grads, name)?;
    if grad_values.len() != params.len() {
        return Err(type_error(
            vm,
            &format!("{name} needs one gradient per parameter"),
        ));
    }
    Ok((params, grad_values))
}

fn shape_from_list(vm: &Vm, value: Value, name: &str) -> Result<Vec<usize>, RuntimeError> {
    let items = list_arg(vm, value, name)?;
    let mut shape = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Value::Int(dim) if dim >= 0 => shape.push(dim as usize),
            _ => {
                return Err(type_error(
                    vm,
                    &format!("{name} shape must be non-negative integers"),
                ));
            }
        }
    }
    Ok(shape)
}

fn float_from_list(vm: &Vm, value: Value, name: &str) -> Result<Vec<f64>, RuntimeError> {
    let items = list_arg(vm, value, name)?;
    let mut data = Vec::with_capacity(items.len());
    for item in items {
        data.push(number(vm, item)?);
    }
    Ok(data)
}

fn encode_tensor(vm: &mut Vm, tensor: &Tensor) -> Value {
    let shape = list_value(
        vm,
        tensor
            .shape()
            .iter()
            .map(|dim| Value::Int(*dim as i64))
            .collect(),
    );
    let data = list_value(
        vm,
        tensor
            .data()
            .iter()
            .map(|value| Value::Float(*value))
            .collect(),
    );
    let dtype = vm.alloc_string(tensor.dtype().name().to_string());
    let entries = vec![
        (vm.alloc_string("shape".to_string()), shape),
        (vm.alloc_string("dtype".to_string()), dtype),
        (vm.alloc_string("data".to_string()), data),
    ];
    vm.alloc_object_value(Object::Dict(DictValue::new(entries)))
}

fn decode_tensor(vm: &mut Vm, value: Value, name: &str) -> Result<Tensor, RuntimeError> {
    let id = dict_arg(vm, value, name)?;
    let shape_key = vm.alloc_string("shape".to_string());
    let data_key = vm.alloc_string("data".to_string());
    let dtype_key = vm.alloc_string("dtype".to_string());
    let shape_value = vm
        .dict_get(id, shape_key)
        .ok_or_else(|| type_error(vm, &format!("{name} entry is missing 'shape'")))?;
    let data_value = vm
        .dict_get(id, data_key)
        .ok_or_else(|| type_error(vm, &format!("{name} entry is missing 'data'")))?;
    let shape = shape_from_list(vm, shape_value, name)?;
    let data = float_from_list(vm, data_value, name)?;
    let dtype = match vm.dict_get(id, dtype_key) {
        Some(value) => {
            let text = text_at(vm, value, name)?;
            DType::parse(&text)
                .ok_or_else(|| type_error(vm, &format!("{name} has an unknown dtype")))?
        }
        None => DType::F64,
    };
    Tensor::new(data, shape, dtype).map_err(|message| type_error(vm, &message))
}

fn dict_entries(vm: &Vm, id: ObjId) -> Vec<(Value, Value)> {
    match vm.heap_get(id) {
        Object::Dict(dict) => dict.iter().copied().collect(),
        _ => unreachable!("dict_arg checked the object kind"),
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

fn push_named(
    vm: &Vm,
    out: &mut Vec<(String, Tensor)>,
    prefix: &str,
    name: &str,
    value: Value,
) -> Result<(), RuntimeError> {
    out.push((format!("{prefix}{name}"), tensor_at(vm, value, name)?));
    Ok(())
}

fn named_parameter_tensors(
    vm: &Vm,
    layer: Value,
    prefix: &str,
    out: &mut Vec<(String, Tensor)>,
) -> Result<(), RuntimeError> {
    let items = list_arg(vm, layer, "layer")?;
    match layer_kind(vm, &items)?.as_str() {
        "linear" => {
            require_len(vm, &items, 5, "linear")?;
            push_named(vm, out, prefix, "weight", items[3])?;
            if !matches!(items[4], Value::Null) {
                push_named(vm, out, prefix, "bias", items[4])?;
            }
        }
        "layer_norm" => {
            require_len(vm, &items, 3, "layer_norm")?;
            push_named(vm, out, prefix, "weight", items[1])?;
            push_named(vm, out, prefix, "bias", items[2])?;
        }
        "embedding" => {
            require_len(vm, &items, 4, "embedding")?;
            push_named(vm, out, prefix, "weight", items[3])?;
        }
        "conv2d" => {
            require_len(vm, &items, 8, "conv2d")?;
            push_named(vm, out, prefix, "weight", items[6])?;
            push_named(vm, out, prefix, "bias", items[7])?;
        }
        "attention" => {
            require_len(vm, &items, 10, "attention")?;
            for (index, head) in ["q_proj", "k_proj", "v_proj", "out_proj"]
                .iter()
                .enumerate()
            {
                push_named(
                    vm,
                    out,
                    prefix,
                    &format!("{head}.weight"),
                    items[2 + index * 2],
                )?;
                push_named(
                    vm,
                    out,
                    prefix,
                    &format!("{head}.bias"),
                    items[3 + index * 2],
                )?;
            }
        }
        "sequential" => {
            require_len(vm, &items, 2, "sequential")?;
            for (index, child) in list_arg(vm, items[1], "sequential layers")?
                .into_iter()
                .enumerate()
            {
                let child_prefix = format!("{prefix}{index}.");
                named_parameter_tensors(vm, child, &child_prefix, out)?;
            }
        }
        "relu" => {}
        other => return Err(type_error(vm, &format!("unknown layer type '{other}'"))),
    }
    Ok(())
}

/// `nn_named_parameters(layer)` maps dotted parameter names to tensors.
///
/// Names follow PyTorch conventions (`0.weight`, `0.bias`, `q_proj.weight`, …)
/// and iterate in the same order as `nn_parameters`.
pub fn named_parameters(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let layer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_named_parameters expects a layer"))?;
    let mut named = Vec::new();
    named_parameter_tensors(vm, layer, "", &mut named)?;
    let mut entries = Vec::with_capacity(named.len());
    for (name, tensor) in named {
        entries.push((vm.alloc_string(name), alloc_tensor(vm, tensor)));
    }
    Ok(vm.alloc_object_value(Object::Dict(DictValue::new(entries))))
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

fn put_parameter(
    vm: &mut Vm,
    id: ObjId,
    index: usize,
    new_params: &[Tensor],
    cursor: &mut usize,
) -> Result<(), RuntimeError> {
    let tensor = new_params
        .get(*cursor)
        .ok_or_else(|| type_error(vm, "optimizer needs one value per parameter"))?
        .clone();
    *cursor += 1;
    let value = alloc_tensor(vm, tensor);
    set_item(vm, id, index, value);
    Ok(())
}

/// Writes `new_params` (in `nn_parameters` order) back into the layer in place.
fn set_parameters(
    vm: &mut Vm,
    layer: Value,
    new_params: &[Tensor],
    cursor: &mut usize,
) -> Result<(), RuntimeError> {
    let Value::Obj(id) = layer else {
        return Err(type_error(vm, "optimizer expects layers"));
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
    match kind.as_str() {
        "linear" => {
            put_parameter(vm, id, 3, new_params, cursor)?;
            if !matches!(items[4], Value::Null) {
                put_parameter(vm, id, 4, new_params, cursor)?;
            }
        }
        "layer_norm" => {
            put_parameter(vm, id, 1, new_params, cursor)?;
            put_parameter(vm, id, 2, new_params, cursor)?;
        }
        "embedding" => put_parameter(vm, id, 3, new_params, cursor)?,
        "conv2d" => {
            put_parameter(vm, id, 6, new_params, cursor)?;
            put_parameter(vm, id, 7, new_params, cursor)?;
        }
        "attention" => {
            for index in 2..10 {
                put_parameter(vm, id, index, new_params, cursor)?;
            }
        }
        "sequential" => {
            for child in list_arg(vm, items[1], "sequential layers")? {
                set_parameters(vm, child, new_params, cursor)?;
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

/// `nn_apply_adamw(layer, grads, state, step, lr[, beta1, beta2, eps, weight_decay])`
///
/// One decoupled-weight-decay Adam step over `nn_parameters(layer)`. `state` is a
/// dictionary holding the first/second moments under `m`/`v`; missing or stale
/// state is initialised to zeros, so callers can start with `{}`.
pub fn apply_adamw(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let layer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_apply_adamw expects a layer"))?;
    let grads = args
        .get(1)
        .copied()
        .ok_or_else(|| type_error(vm, "nn_apply_adamw expects gradients"))?;
    let state = dict_arg(
        vm,
        args.get(2)
            .copied()
            .ok_or_else(|| type_error(vm, "nn_apply_adamw expects state"))?,
        "nn_apply_adamw",
    )?;
    let step = signed_int_arg(vm, args, 3, "nn_apply_adamw")?;
    if step <= 0 {
        return Err(type_error(vm, "nn_apply_adamw step must be positive"));
    }
    let lr = number(
        vm,
        args.get(4)
            .copied()
            .ok_or_else(|| type_error(vm, "nn_apply_adamw expects a learning rate"))?,
    )?;
    if lr < 0.0 {
        return Err(type_error(
            vm,
            "nn_apply_adamw learning rate must be non-negative",
        ));
    }
    let beta1 = optional_number(vm, args.get(5).copied(), 0.9)?;
    let beta2 = optional_number(vm, args.get(6).copied(), 0.999)?;
    let eps = optional_number(vm, args.get(7).copied(), 1e-8)?;
    let weight_decay = optional_number(vm, args.get(8).copied(), 0.0)?;
    if !(0.0..1.0).contains(&beta1) {
        return Err(type_error(vm, "nn_apply_adamw beta1 must be in [0, 1)"));
    }
    if !(0.0..1.0).contains(&beta2) {
        return Err(type_error(vm, "nn_apply_adamw beta2 must be in [0, 1)"));
    }
    if eps <= 0.0 {
        return Err(type_error(vm, "nn_apply_adamw eps must be positive"));
    }
    if weight_decay < 0.0 {
        return Err(type_error(
            vm,
            "nn_apply_adamw weight_decay must be non-negative",
        ));
    }

    let (params, grad_values) = optimizer_params(vm, layer, grads, "nn_apply_adamw")?;
    let m_id = state_list(vm, state, "m", &params)?;
    let v_id = state_list(vm, state, "v", &params)?;
    let m_items = list_arg(vm, Value::Obj(m_id), "adamw m")?;
    let v_items = list_arg(vm, Value::Obj(v_id), "adamw v")?;

    let correction1 = 1.0 - beta1.powf(step as f64);
    let correction2 = 1.0 - beta2.powf(step as f64);
    let mut next_params = Vec::with_capacity(params.len());
    for (index, (param, grad_value)) in params.iter().zip(&grad_values).enumerate() {
        let grad = tensor_at(vm, *grad_value, "gradient")?;
        if grad.shape() != param.shape() {
            return Err(type_error(
                vm,
                "nn_apply_adamw gradient shape must match the parameter shape",
            ));
        }
        let old_m = tensor_at(vm, m_items[index], "adamw m")?;
        let old_v = tensor_at(vm, v_items[index], "adamw v")?;
        let m = combine(
            vm,
            &scale_tensor(vm, &old_m, beta1)?,
            &scale_tensor(vm, &grad, 1.0 - beta1)?,
            "add",
        )?;
        let grad_sq = combine(vm, &grad, &grad, "mul")?;
        let v = combine(
            vm,
            &scale_tensor(vm, &old_v, beta2)?,
            &scale_tensor(vm, &grad_sq, 1.0 - beta2)?,
            "add",
        )?;
        let m_hat = scale_tensor(vm, &m, 1.0 / correction1)?;
        let v_hat = scale_tensor(vm, &v, 1.0 / correction2)?;
        let denominator = combine(
            vm,
            &combine(vm, &v_hat, &Tensor::scalar(0.5), "pow")?,
            &Tensor::scalar(eps),
            "add",
        )?;
        let update = combine(vm, &m_hat, &denominator, "div")?;
        let decayed = combine(
            vm,
            param,
            &scale_tensor(vm, param, lr * weight_decay)?,
            "sub",
        )?;
        let next = combine(vm, &decayed, &scale_tensor(vm, &update, lr)?, "sub")?;
        let m_value = alloc_tensor(vm, m);
        set_item(vm, m_id, index, m_value);
        let v_value = alloc_tensor(vm, v);
        set_item(vm, v_id, index, v_value);
        next_params.push(next.detach().as_leaf());
    }
    let mut cursor = 0;
    set_parameters(vm, layer, &next_params, &mut cursor)?;
    Ok(layer)
}

/// `nn_apply_momentum(layer, grads, state, lr, momentum)`
///
/// One classical momentum step (`buf = momentum*buf - lr*grad; p += buf`),
/// matching `sgd_momentum_update`. `state` stores the velocity under `buf`.
pub fn apply_momentum(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let layer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_apply_momentum expects a layer"))?;
    let grads = args
        .get(1)
        .copied()
        .ok_or_else(|| type_error(vm, "nn_apply_momentum expects gradients"))?;
    let state = dict_arg(
        vm,
        args.get(2)
            .copied()
            .ok_or_else(|| type_error(vm, "nn_apply_momentum expects state"))?,
        "nn_apply_momentum",
    )?;
    let lr = number(
        vm,
        args.get(3)
            .copied()
            .ok_or_else(|| type_error(vm, "nn_apply_momentum expects a learning rate"))?,
    )?;
    if lr < 0.0 {
        return Err(type_error(
            vm,
            "nn_apply_momentum learning rate must be non-negative",
        ));
    }
    let momentum = number(
        vm,
        args.get(4)
            .copied()
            .ok_or_else(|| type_error(vm, "nn_apply_momentum expects momentum"))?,
    )?;
    if !(0.0..=1.0).contains(&momentum) {
        return Err(type_error(
            vm,
            "nn_apply_momentum momentum must be in [0, 1]",
        ));
    }

    let (params, grad_values) = optimizer_params(vm, layer, grads, "nn_apply_momentum")?;
    let buf_id = state_list(vm, state, "buf", &params)?;
    let buf_items = list_arg(vm, Value::Obj(buf_id), "momentum buf")?;

    let mut next_params = Vec::with_capacity(params.len());
    for (index, (param, grad_value)) in params.iter().zip(&grad_values).enumerate() {
        let grad = tensor_at(vm, *grad_value, "gradient")?;
        if grad.shape() != param.shape() {
            return Err(type_error(
                vm,
                "nn_apply_momentum gradient shape must match the parameter shape",
            ));
        }
        let old = tensor_at(vm, buf_items[index], "momentum buf")?;
        let buf = combine(
            vm,
            &scale_tensor(vm, &old, momentum)?,
            &scale_tensor(vm, &grad, lr)?,
            "sub",
        )?;
        let next = combine(vm, param, &buf, "add")?;
        let buf_value = alloc_tensor(vm, buf);
        set_item(vm, buf_id, index, buf_value);
        next_params.push(next.detach().as_leaf());
    }
    let mut cursor = 0;
    set_parameters(vm, layer, &next_params, &mut cursor)?;
    Ok(layer)
}

/// `nn_parameters_to_lists(layer)` serialises parameters to plain lists.
///
/// Each entry is `{"shape": [...], "dtype": "...", "data": [...]}` in
/// `nn_parameters` order, so the result can be stored as JSON and reloaded with
/// `nn_parameters_from_lists`.
pub fn parameters_to_lists(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let layer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_parameters_to_lists expects a layer"))?;
    let mut params = Vec::new();
    parameter_tensors(vm, layer, &mut params)?;
    let mut out = Vec::with_capacity(params.len());
    for param in &params {
        out.push(encode_tensor(vm, param));
    }
    Ok(list_value(vm, out))
}

/// `nn_parameters_from_lists(layer, entries)` restores parameters in order.
pub fn parameters_from_lists(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let layer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_parameters_from_lists expects a layer"))?;
    let entries = list_arg(
        vm,
        args.get(1)
            .copied()
            .ok_or_else(|| type_error(vm, "nn_parameters_from_lists expects entries"))?,
        "nn_parameters_from_lists",
    )?;
    let mut params = Vec::new();
    parameter_tensors(vm, layer, &mut params)?;
    if entries.len() != params.len() {
        return Err(type_error(
            vm,
            "nn_parameters_from_lists needs one entry per parameter",
        ));
    }
    let mut next = Vec::with_capacity(params.len());
    for (entry, old) in entries.iter().zip(&params) {
        let tensor = decode_tensor(vm, *entry, "nn_parameters_from_lists")?.as_leaf();
        if tensor.shape() != old.shape() {
            return Err(type_error(
                vm,
                "nn_parameters_from_lists shape must match the parameter shape",
            ));
        }
        next.push(tensor);
    }
    let mut cursor = 0;
    set_parameters(vm, layer, &next, &mut cursor)?;
    Ok(layer)
}

fn optimizer_state_items(
    vm: &Vm,
    key: Value,
    value: Value,
    name: &str,
) -> Result<Vec<Value>, RuntimeError> {
    list_arg(vm, value, name).map_err(|_| {
        type_error(
            vm,
            &format!("{name} key {} must be a list", vm.value_to_string(key)),
        )
    })
}

/// `nn_optimizer_to_lists(state)` serialises moment tensors to plain lists.
pub fn optimizer_to_lists(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let state = dict_arg(
        vm,
        args.first()
            .copied()
            .ok_or_else(|| type_error(vm, "nn_optimizer_to_lists expects state"))?,
        "nn_optimizer_to_lists",
    )?;
    let mut out = Vec::new();
    for (key, value) in dict_entries(vm, state) {
        let items = optimizer_state_items(vm, key, value, "optimizer state")?;
        let mut encoded = Vec::with_capacity(items.len());
        for item in items {
            let tensor = tensor_at(vm, item, "optimizer state")?;
            encoded.push(encode_tensor(vm, &tensor));
        }
        out.push((key, list_value(vm, encoded)));
    }
    Ok(vm.alloc_object_value(Object::Dict(DictValue::new(out))))
}

/// `nn_optimizer_from_lists(mapping)` rebuilds moment tensors from lists.
pub fn optimizer_from_lists(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let mapping = dict_arg(
        vm,
        args.first()
            .copied()
            .ok_or_else(|| type_error(vm, "nn_optimizer_from_lists expects a mapping"))?,
        "nn_optimizer_from_lists",
    )?;
    let mut out = Vec::new();
    for (key, value) in dict_entries(vm, mapping) {
        let items = optimizer_state_items(vm, key, value, "optimizer state")?;
        let mut tensors = Vec::with_capacity(items.len());
        for item in items {
            let tensor = decode_tensor(vm, item, "nn_optimizer_from_lists")?;
            tensors.push(alloc_tensor(vm, tensor));
        }
        out.push((key, list_value(vm, tensors)));
    }
    Ok(vm.alloc_object_value(Object::Dict(DictValue::new(out))))
}

fn optimizer_field(vm: &mut Vm, id: ObjId, key: &str) -> Result<Value, RuntimeError> {
    let key_value = vm.alloc_string(key.to_string());
    vm.dict_get(id, key_value)
        .ok_or_else(|| type_error(vm, &format!("optimizer is missing '{key}'")))
}

fn optimizer_field_number(vm: &mut Vm, id: ObjId, key: &str) -> Result<f64, RuntimeError> {
    let value = optimizer_field(vm, id, key)?;
    number(vm, value)
}

fn optimizer_field_int(vm: &mut Vm, id: ObjId, key: &str) -> Result<usize, RuntimeError> {
    match optimizer_field(vm, id, key)? {
        Value::Int(value) if value >= 0 => Ok(value as usize),
        _ => Err(type_error(
            vm,
            &format!("optimizer '{key}' must be a non-negative integer"),
        )),
    }
}

fn optimizer_field_text(vm: &mut Vm, id: ObjId, key: &str) -> Result<String, RuntimeError> {
    let value = optimizer_field(vm, id, key)?;
    text_at(vm, value, "optimizer")
}

fn valid_optimizer_kind(vm: &Vm, kind: &str) -> Result<(), RuntimeError> {
    if matches!(kind, "adamw" | "momentum" | "sgd") {
        Ok(())
    } else {
        Err(type_error(
            vm,
            "nn_optimizer kind must be adamw, momentum or sgd",
        ))
    }
}

/// `nn_optimizer(kind, lr[, beta1, beta2, eps, weight_decay, momentum])`
///
/// Builds a plain-dict optimizer that bundles hyperparameters, step and moment
/// state, so callers do not thread them through every update.
pub fn optimizer(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let kind_value = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_optimizer expects a kind"))?;
    let kind = text_at(vm, kind_value, "nn_optimizer")?;
    valid_optimizer_kind(vm, &kind)?;
    let lr = number(
        vm,
        args.get(1)
            .copied()
            .ok_or_else(|| type_error(vm, "nn_optimizer expects a learning rate"))?,
    )?;
    let beta1 = optional_number(vm, args.get(2).copied(), 0.9)?;
    let beta2 = optional_number(vm, args.get(3).copied(), 0.999)?;
    let eps = optional_number(vm, args.get(4).copied(), 1e-8)?;
    let weight_decay = optional_number(vm, args.get(5).copied(), 0.0)?;
    let momentum = optional_number(vm, args.get(6).copied(), 0.9)?;
    if lr < 0.0 {
        return Err(type_error(
            vm,
            "nn_optimizer learning rate must be non-negative",
        ));
    }
    if !(0.0..1.0).contains(&beta1) {
        return Err(type_error(vm, "nn_optimizer beta1 must be in [0, 1)"));
    }
    if !(0.0..1.0).contains(&beta2) {
        return Err(type_error(vm, "nn_optimizer beta2 must be in [0, 1)"));
    }
    if eps <= 0.0 {
        return Err(type_error(vm, "nn_optimizer eps must be positive"));
    }
    if weight_decay < 0.0 {
        return Err(type_error(
            vm,
            "nn_optimizer weight_decay must be non-negative",
        ));
    }
    if !(0.0..=1.0).contains(&momentum) {
        return Err(type_error(vm, "nn_optimizer momentum must be in [0, 1]"));
    }
    let state = vm.alloc_object_value(Object::Dict(DictValue::new(Vec::new())));
    let entries = vec![
        (vm.alloc_string("kind".to_string()), kind_value),
        (vm.alloc_string("lr".to_string()), Value::Float(lr)),
        (vm.alloc_string("beta1".to_string()), Value::Float(beta1)),
        (vm.alloc_string("beta2".to_string()), Value::Float(beta2)),
        (vm.alloc_string("eps".to_string()), Value::Float(eps)),
        (
            vm.alloc_string("weight_decay".to_string()),
            Value::Float(weight_decay),
        ),
        (
            vm.alloc_string("momentum".to_string()),
            Value::Float(momentum),
        ),
        (vm.alloc_string("step".to_string()), Value::Int(0)),
        (vm.alloc_string("state".to_string()), state),
    ];
    Ok(vm.alloc_object_value(Object::Dict(DictValue::new(entries))))
}

/// `nn_optimizer_step(optimizer, layer, grads)` applies one step in place.
///
/// The step counter is incremented before the update so Adam bias correction
/// sees `1..=n`, matching `nn_apply_adamw`.
pub fn optimizer_step(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let optimizer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_optimizer_step expects an optimizer"))?;
    let optimizer_id = dict_arg(vm, optimizer, "nn_optimizer_step")?;
    let layer = args
        .get(1)
        .copied()
        .ok_or_else(|| type_error(vm, "nn_optimizer_step expects a layer"))?;
    let grads = args
        .get(2)
        .copied()
        .ok_or_else(|| type_error(vm, "nn_optimizer_step expects gradients"))?;
    let kind = optimizer_field_text(vm, optimizer_id, "kind")?;
    valid_optimizer_kind(vm, &kind)?;
    let lr = optimizer_field_number(vm, optimizer_id, "lr")?;
    let step = optimizer_field_int(vm, optimizer_id, "step")?;
    let next_step = step
        .checked_add(1)
        .ok_or_else(|| type_error(vm, "nn_optimizer_step step overflow"))?;
    let state_value = optimizer_field(vm, optimizer_id, "state")?;
    let state_id = dict_arg(vm, state_value, "nn_optimizer_step")?;
    match kind.as_str() {
        "adamw" => {
            let beta1 = optimizer_field_number(vm, optimizer_id, "beta1")?;
            let beta2 = optimizer_field_number(vm, optimizer_id, "beta2")?;
            let eps = optimizer_field_number(vm, optimizer_id, "eps")?;
            let weight_decay = optimizer_field_number(vm, optimizer_id, "weight_decay")?;
            apply_adamw(
                vm,
                &[
                    layer,
                    grads,
                    Value::Obj(state_id),
                    Value::Int(next_step as i64),
                    Value::Float(lr),
                    Value::Float(beta1),
                    Value::Float(beta2),
                    Value::Float(eps),
                    Value::Float(weight_decay),
                ],
            )?;
        }
        "momentum" => {
            let momentum = optimizer_field_number(vm, optimizer_id, "momentum")?;
            apply_momentum(
                vm,
                &[
                    layer,
                    grads,
                    Value::Obj(state_id),
                    Value::Float(lr),
                    Value::Float(momentum),
                ],
            )?;
        }
        _ => {
            apply_grad(vm, &[layer, grads, Value::Float(lr), Value::Null])?;
        }
    }
    let step_key = vm.alloc_string("step".to_string());
    vm.dict_set(optimizer_id, step_key, Value::Int(next_step as i64));
    Ok(optimizer)
}

/// `nn_optimizer_state_dict(optimizer)` returns a JSON-friendly snapshot.
pub fn optimizer_state_dict(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let optimizer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_optimizer_state_dict expects an optimizer"))?;
    let optimizer_id = dict_arg(vm, optimizer, "nn_optimizer_state_dict")?;
    let state_value = optimizer_field(vm, optimizer_id, "state")?;
    let state_id = dict_arg(vm, state_value, "nn_optimizer_state_dict")?;
    let encoded_state = optimizer_to_lists(vm, &[Value::Obj(state_id)])?;
    let mut entries = Vec::new();
    for key in [
        "kind",
        "lr",
        "beta1",
        "beta2",
        "eps",
        "weight_decay",
        "momentum",
        "step",
    ] {
        let value = optimizer_field(vm, optimizer_id, key)?;
        entries.push((vm.alloc_string(key.to_string()), value));
    }
    entries.push((vm.alloc_string("state".to_string()), encoded_state));
    Ok(vm.alloc_object_value(Object::Dict(DictValue::new(entries))))
}

/// `nn_optimizer_load_state_dict(optimizer, snapshot)` restores a snapshot.
pub fn optimizer_load_state_dict(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let optimizer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_optimizer_load_state_dict expects an optimizer"))?;
    let optimizer_id = dict_arg(vm, optimizer, "nn_optimizer_load_state_dict")?;
    let snapshot = args
        .get(1)
        .copied()
        .ok_or_else(|| type_error(vm, "nn_optimizer_load_state_dict expects a snapshot"))?;
    let snapshot_id = dict_arg(vm, snapshot, "nn_optimizer_load_state_dict")?;
    let state_value = optimizer_field(vm, snapshot_id, "state")?;
    let decoded = optimizer_from_lists(vm, &[state_value])?;
    let state_key = vm.alloc_string("state".to_string());
    vm.dict_set(optimizer_id, state_key, decoded);
    for key in [
        "kind",
        "lr",
        "beta1",
        "beta2",
        "eps",
        "weight_decay",
        "momentum",
        "step",
    ] {
        let value = optimizer_field(vm, snapshot_id, key)?;
        if key == "kind" {
            let kind = text_at(vm, value, "nn_optimizer_load_state_dict")?;
            valid_optimizer_kind(vm, &kind)?;
        }
        let key_value = vm.alloc_string(key.to_string());
        vm.dict_set(optimizer_id, key_value, value);
    }
    Ok(optimizer)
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
