//! One layer traversal shared by parameter listing and in-place writes.

use cortex_vm::{DictValue, ObjId, Object, RuntimeError, Tensor, Value, Vm};

use crate::type_error;

use super::{alloc_tensor, layer_kind, list_arg, list_value, require_len, set_item, tensor_at};

/// One trainable slot: the layer list that owns it, its index inside that list,
/// the value stored there, and the dotted name used by `nn_named_parameters`.
pub(crate) struct Slot {
    pub name: String,
    pub layer: ObjId,
    pub index: usize,
    pub value: Value,
}

/// Yields every trainable slot of `layer` in `nn_parameters` order.
///
/// This is the only place that knows which slots are trainable, so flat
/// parameters, names and in-place writes cannot drift apart.
pub(crate) fn slots(vm: &Vm, layer: Value) -> Result<Vec<Slot>, RuntimeError> {
    let mut out = Vec::new();
    collect(vm, layer, "", &mut out)?;
    Ok(out)
}

fn push(
    out: &mut Vec<Slot>,
    prefix: &str,
    name: &str,
    layer: ObjId,
    index: usize,
    items: &[Value],
) {
    out.push(Slot {
        name: format!("{prefix}{name}"),
        layer,
        index,
        value: items[index],
    });
}

fn collect(vm: &Vm, layer: Value, prefix: &str, out: &mut Vec<Slot>) -> Result<(), RuntimeError> {
    let Value::Obj(id) = layer else {
        return Err(type_error(vm, "layer must be a list"));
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
        "relu" => 0,
        other => return Err(type_error(vm, &format!("unknown layer type '{other}'"))),
    };
    if needed > 0 {
        require_len(vm, &items, needed, &kind)?;
    }
    match kind.as_str() {
        "linear" => {
            push(out, prefix, "weight", id, 3, &items);
            if !matches!(items[4], Value::Null) {
                push(out, prefix, "bias", id, 4, &items);
            }
        }
        "layer_norm" => {
            push(out, prefix, "weight", id, 1, &items);
            push(out, prefix, "bias", id, 2, &items);
        }
        "embedding" => push(out, prefix, "weight", id, 3, &items),
        "conv2d" => {
            push(out, prefix, "weight", id, 6, &items);
            push(out, prefix, "bias", id, 7, &items);
        }
        "attention" => {
            for (index, head) in ["q_proj", "k_proj", "v_proj", "out_proj"]
                .iter()
                .enumerate()
            {
                push(
                    out,
                    prefix,
                    &format!("{head}.weight"),
                    id,
                    2 + index * 2,
                    &items,
                );
                push(
                    out,
                    prefix,
                    &format!("{head}.bias"),
                    id,
                    3 + index * 2,
                    &items,
                );
            }
        }
        "sequential" => {
            for (index, child) in list_arg(vm, items[1], "sequential layers")?
                .into_iter()
                .enumerate()
            {
                collect(vm, child, &format!("{prefix}{index}."), out)?;
            }
        }
        "relu" => {}
        other => return Err(type_error(vm, &format!("unknown layer type '{other}'"))),
    }
    Ok(())
}

/// Writes `tensor` into the slot in place.
pub(crate) fn set_slot(vm: &mut Vm, slot: &Slot, tensor: Tensor) {
    let value = alloc_tensor(vm, tensor);
    set_item(vm, slot.layer, slot.index, value);
}

/// `nn_parameters(layer)` returns every trainable tensor in order.
pub fn parameters(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let layer = args
        .first()
        .copied()
        .ok_or_else(|| type_error(vm, "nn_parameters expects a layer"))?;
    let mut values = Vec::new();
    for slot in slots(vm, layer)? {
        let tensor = tensor_at(vm, slot.value, "parameter")?;
        values.push(alloc_tensor(vm, tensor));
    }
    Ok(list_value(vm, values))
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
    let mut entries = Vec::new();
    for slot in slots(vm, layer)? {
        let tensor = tensor_at(vm, slot.value, "parameter")?;
        entries.push((vm.alloc_string(slot.name), alloc_tensor(vm, tensor)));
    }
    Ok(vm.alloc_object_value(Object::Dict(DictValue::new(entries))))
}
