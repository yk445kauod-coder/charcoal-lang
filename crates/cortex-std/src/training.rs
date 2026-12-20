//! Training helpers: no-grad scopes, learning-rate schedules and clipping.

use cortex_vm::{NativeValue, Object, RuntimeError, Tensor, Value, Vm};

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

fn number_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<f64, RuntimeError> {
    args.get(index)
        .copied()
        .ok_or_else(|| type_error(vm, &format!("{name} expects a number")))
        .and_then(|value| number(vm, value))
}

fn tensor_at(vm: &Vm, value: Value, name: &str) -> Result<Tensor, RuntimeError> {
    let Value::Obj(id) = value else {
        return Err(type_error(vm, &format!("{name} expects tensors")));
    };
    match vm.heap_get(id) {
        Object::Native(native) => native
            .downcast_ref::<Tensor>()
            .cloned()
            .ok_or_else(|| type_error(vm, &format!("{name} expects tensors"))),
        _ => Err(type_error(vm, &format!("{name} expects tensors"))),
    }
}

fn tensor_list(vm: &Vm, value: Value, name: &str) -> Result<Vec<Tensor>, RuntimeError> {
    let Value::Obj(id) = value else {
        return Err(type_error(vm, &format!("{name} expects a list of tensors")));
    };
    let Object::List(items) = vm.heap_get(id) else {
        return Err(type_error(vm, &format!("{name} expects a list of tensors")));
    };
    items
        .iter()
        .map(|item| tensor_at(vm, *item, name))
        .collect()
}

/// `no_grad(f)` calls `f()` with graph recording disabled.
pub fn no_grad(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let callback = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "no_grad expects a function"))?;
    let previous = cortex_vm::set_no_grad(true);
    let result = vm.call_value(callback, Vec::new());
    cortex_vm::set_no_grad(previous);
    result
}

/// `grad_enabled()` reports whether graph recording is active.
pub fn grad_enabled(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let _ = vm;
    Ok(Value::Bool(!cortex_vm::no_grad_active()))
}

/// `lr_warmup_cosine(step, total, base_lr, warmup)` returns the current rate.
pub fn warmup_cosine(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let step = int_arg(vm, args, 0, "lr_warmup_cosine")?;
    let total = int_arg(vm, args, 1, "lr_warmup_cosine")?.max(1);
    let base = number_arg(vm, args, 2, "lr_warmup_cosine")?;
    let warmup = int_arg(vm, args, 3, "lr_warmup_cosine")?;
    let step = step.min(total);
    let rate = if step < warmup {
        base * step as f64 / warmup.max(1) as f64
    } else {
        let progress = (step - warmup) as f64 / (total - warmup).max(1) as f64;
        base * 0.5 * (1.0 + (std::f64::consts::PI * progress).cos())
    };
    Ok(Value::Float(rate.max(0.0)))
}

/// `loss_scale(loss, factor)` multiplies a loss before backward.
pub fn loss_scale(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let loss = tensor_at(
        vm,
        args.first()
            .copied()
            .ok_or_else(|| type_error(vm, "loss_scale expects a tensor"))?,
        "loss_scale",
    )?;
    let factor = number_arg(vm, args, 1, "loss_scale")?;
    if factor <= 0.0 {
        return Err(type_error(vm, "loss_scale factor must be positive"));
    }
    let scaled = loss
        .broadcast_binary(&Tensor::scalar(factor), "mul")
        .map_err(|message| type_error(vm, &message))?;
    Ok(vm.alloc_object_value(Object::Native(NativeValue::new("tensor", scaled))))
}

/// `loss_unscale(grads, factor)` divides scaled gradients before clipping.
pub fn loss_unscale(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let grads = tensor_list(
        vm,
        args.first()
            .copied()
            .ok_or_else(|| type_error(vm, "loss_unscale expects gradients"))?,
        "loss_unscale",
    )?;
    let factor = number_arg(vm, args, 1, "loss_unscale")?;
    if factor <= 0.0 {
        return Err(type_error(vm, "loss_unscale factor must be positive"));
    }
    let mut items = Vec::with_capacity(grads.len());
    for grad in &grads {
        let unscaled = grad
            .broadcast_binary(&Tensor::scalar(factor), "div")
            .map_err(|message| type_error(vm, &message))?;
        items.push(vm.alloc_object_value(Object::Native(NativeValue::new("tensor", unscaled))));
    }
    Ok(vm.alloc_object_value(Object::List(items)))
}

fn scale_tensor(vm: &mut Vm, tensor: &Tensor, scale: f64) -> Value {
    let data = tensor.data().iter().map(|value| value * scale).collect();
    match Tensor::new(data, tensor.shape().to_vec(), tensor.dtype()) {
        Ok(tensor) => vm.alloc_object_value(Object::Native(cortex_vm::NativeValue::new(
            "tensor", tensor,
        ))),
        Err(_) => vm.alloc_object_value(Object::Native(cortex_vm::NativeValue::new(
            "tensor",
            tensor.clone(),
        ))),
    }
}

/// `clip_grad_norm(grads, max_norm)` scales gradients by their global norm.
pub fn clip_tensor_grad_norm(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let grads = tensor_list(
        vm,
        args.first()
            .copied()
            .ok_or_else(|| type_error(vm, "tensor_clip_grad_norm expects gradients"))?,
        "tensor_clip_grad_norm",
    )?;
    let max_norm = number_arg(vm, args, 1, "tensor_clip_grad_norm")?;
    let total: f64 = grads
        .iter()
        .flat_map(|tensor| tensor.data())
        .map(|value| value * value)
        .sum::<f64>()
        .sqrt();
    let scale = if total > max_norm && total > 0.0 {
        max_norm / total
    } else {
        1.0
    };
    let items = grads
        .iter()
        .map(|tensor| scale_tensor(vm, tensor, scale))
        .collect();
    Ok(vm.alloc_object_value(Object::List(items)))
}

/// `clip_grad_value(grads, max_value)` clamps every gradient element.
pub fn clip_tensor_grad_value(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let grads = tensor_list(
        vm,
        args.first()
            .copied()
            .ok_or_else(|| type_error(vm, "tensor_clip_grad_value expects gradients"))?,
        "tensor_clip_grad_value",
    )?;
    let max_value = number_arg(vm, args, 1, "tensor_clip_grad_value")?.abs();
    let items = grads
        .iter()
        .map(|tensor| {
            let data = tensor
                .data()
                .iter()
                .map(|value| value.clamp(-max_value, max_value))
                .collect();
            match Tensor::new(data, tensor.shape().to_vec(), tensor.dtype()) {
                Ok(tensor) => vm.alloc_object_value(Object::Native(cortex_vm::NativeValue::new(
                    "tensor", tensor,
                ))),
                Err(_) => vm.alloc_object_value(Object::Native(cortex_vm::NativeValue::new(
                    "tensor",
                    tensor.clone(),
                ))),
            }
        })
        .collect();
    Ok(vm.alloc_object_value(Object::List(items)))
}
