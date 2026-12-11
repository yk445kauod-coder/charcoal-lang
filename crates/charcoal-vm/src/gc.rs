use crate::value::{ObjId, Object, Value};

pub fn mark(roots: &[Value], slots: &[Option<Object>]) -> Vec<bool> {
    let mut marked = vec![false; slots.len()];
    let mut stack = Vec::new();
    for root in roots {
        push_value(root, &mut stack);
    }
    while let Some(id) = stack.pop() {
        let index = id.0 as usize;
        if index >= slots.len() || marked[index] {
            continue;
        }
        let Some(object) = &slots[index] else {
            continue;
        };
        marked[index] = true;
        match object {
            Object::List(items) => {
                for item in items {
                    push_value(item, &mut stack);
                }
            }
            Object::Dict(entries) => {
                for (key, value) in entries {
                    push_value(key, &mut stack);
                    push_value(value, &mut stack);
                }
            }
            Object::Str(_) | Object::Function(_) => {}
        }
    }
    marked
}

fn push_value(value: &Value, stack: &mut Vec<ObjId>) {
    if let Value::Obj(id) = value {
        stack.push(*id);
    }
}
