//! Plain-list (JSON-friendly) checkpoint encoding for parameters and moments.

use super::*;

use crate::type_error;

use super::params::{set_slot, slots};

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
    let mut out = Vec::new();
    for slot in slots(vm, layer)? {
        let tensor = tensor_at(vm, slot.value, "parameter")?;
        out.push(encode_tensor(vm, &tensor));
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
    let slots = slots(vm, layer)?;
    if entries.len() != slots.len() {
        return Err(type_error(
            vm,
            "nn_parameters_from_lists needs one entry per parameter",
        ));
    }
    let mut next = Vec::with_capacity(slots.len());
    for (entry, slot) in entries.iter().zip(&slots) {
        let tensor = decode_tensor(vm, *entry, "nn_parameters_from_lists")?.as_leaf();
        let old = tensor_at(vm, slot.value, "parameter")?;
        if tensor.shape() != old.shape() {
            return Err(type_error(
                vm,
                "nn_parameters_from_lists shape must match the parameter shape",
            ));
        }
        next.push(tensor);
    }
    for (slot, tensor) in slots.iter().zip(next) {
        set_slot(vm, slot, tensor);
    }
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
