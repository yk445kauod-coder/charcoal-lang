//! Optimizers and in-place parameter updates.

use super::*;

use crate::type_error;

use super::params::{set_slot, slots};

/// Returns the state list stored under `key`, creating a zeroed list of tensors
/// shaped like `params` when the key is missing. A present value that is not a
/// matching list is an error rather than a silent reset.
/// Reads a state entry without touching it: `None` when absent, an error when
/// present but unusable. Validation is separated from creation so a failing
/// call never leaves half-initialised state behind.
fn existing_state(
    vm: &mut Vm,
    state: ObjId,
    key: &str,
    params: &[Tensor],
) -> Result<Option<ObjId>, RuntimeError> {
    let key_value = vm.alloc_string(key.to_string());
    let Some(value) = vm.dict_get(state, key_value) else {
        return Ok(None);
    };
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
        return Ok(Some(id));
    }
    Err(type_error(
        vm,
        &format!(
            "optimizer state '{key}' does not match the model; start from an empty dict to reinitialise"
        ),
    ))
}

fn init_state(vm: &mut Vm, state: ObjId, key: &str, params: &[Tensor]) -> ObjId {
    let zeros: Vec<Value> = params
        .iter()
        .map(|param| alloc_tensor(vm, zeros_like(param)))
        .collect();
    let list = list_value(vm, zeros);
    let Value::Obj(id) = list else {
        unreachable!("list_value always allocates an object")
    };
    let key_value = vm.alloc_string(key.to_string());
    vm.dict_set(state, key_value, list);
    id
}

/// Rejects gradients that cannot be applied before any state is created.
fn check_grad_shapes(
    vm: &Vm,
    params: &[Tensor],
    grad_values: &[Value],
    name: &str,
) -> Result<(), RuntimeError> {
    for (param, grad_value) in params.iter().zip(grad_values) {
        let grad = tensor_at(vm, *grad_value, "gradient")?;
        if grad.shape() != param.shape() {
            return Err(type_error(
                vm,
                &format!("{name} gradient shape must match the parameter shape"),
            ));
        }
    }
    Ok(())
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
    for slot in slots(vm, layer)? {
        params.push(tensor_at(vm, slot.value, "parameter")?);
    }
    let grad_values = list_arg(vm, grads, name)?;
    if grad_values.len() != params.len() {
        return Err(type_error(
            vm,
            &format!("{name} needs one gradient per parameter"),
        ));
    }
    Ok((params, grad_values))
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
    for slot in slots(vm, layer)? {
        let old = tensor_at(vm, slot.value, "parameter")?;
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
        set_slot(vm, &slot, next);
    }
    Ok(())
}

/// Writes `new_params` (in `nn_parameters` order) back into the layer in place.
fn set_parameters(
    vm: &mut Vm,
    layer: Value,
    new_params: &[Tensor],
    cursor: &mut usize,
) -> Result<(), RuntimeError> {
    for slot in slots(vm, layer)? {
        let tensor = new_params
            .get(*cursor)
            .ok_or_else(|| type_error(vm, "optimizer needs one value per parameter"))?
            .clone();
        *cursor += 1;
        set_slot(vm, &slot, tensor);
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
    check_grad_shapes(vm, &params, &grad_values, "nn_apply_adamw")?;
    let m_existing = existing_state(vm, state, "m", &params)?;
    let v_existing = existing_state(vm, state, "v", &params)?;
    let m_id = match m_existing {
        Some(id) => id,
        None => init_state(vm, state, "m", &params),
    };
    let v_id = match v_existing {
        Some(id) => id,
        None => init_state(vm, state, "v", &params),
    };
    let m_items = list_arg(vm, Value::Obj(m_id), "adamw m")?;
    let v_items = list_arg(vm, Value::Obj(v_id), "adamw v")?;

    let correction1 = 1.0 - beta1.powf(step as f64);
    let correction2 = 1.0 - beta2.powf(step as f64);
    let mut next_params = Vec::with_capacity(params.len());
    for (index, (param, grad_value)) in params.iter().zip(&grad_values).enumerate() {
        let grad = tensor_at(vm, *grad_value, "gradient")?;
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
    check_grad_shapes(vm, &params, &grad_values, "nn_apply_momentum")?;
    let buf_id = match existing_state(vm, state, "buf", &params)? {
        Some(id) => id,
        None => init_state(vm, state, "buf", &params),
    };
    let buf_items = list_arg(vm, Value::Obj(buf_id), "momentum buf")?;

    let mut next_params = Vec::with_capacity(params.len());
    for (index, (param, grad_value)) in params.iter().zip(&grad_values).enumerate() {
        let grad = tensor_at(vm, *grad_value, "gradient")?;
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
