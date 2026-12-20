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
            Object::Dict(entries) | Object::Set(entries) => {
                for (key, value) in entries {
                    push_value(key, &mut stack);
                    push_value(value, &mut stack);
                }
            }
            Object::Class(class) => {
                if let Some(base) = class.base {
                    stack.push(base);
                }
                for (_, method) in &class.methods {
                    push_value(method, &mut stack);
                }
            }
            Object::Instance(instance) => {
                stack.push(instance.class);
                for (_, value) in &instance.fields {
                    push_value(value, &mut stack);
                }
            }
            Object::BoundMethod(bound) => {
                stack.push(bound.receiver);
                push_value(&bound.method, &mut stack);
            }
            Object::UnboundMethod(unbound) => push_value(&unbound.method, &mut stack),
            Object::Future(future) => match &future.state {
                crate::value::FutureState::Fulfilled(value)
                | crate::value::FutureState::Rejected(value) => push_value(value, &mut stack),
                crate::value::FutureState::Pending | crate::value::FutureState::Cancelled => {}
            },
            Object::Closure(closure) => {
                for capture in &closure.captures {
                    push_value(capture, &mut stack);
                }
            }
            Object::Cell(value) => push_value(value, &mut stack),
            Object::Str(_) | Object::Function(_) | Object::Native(_) | Object::Decimal(_) => {}
        }
    }
    marked
}

fn push_value(value: &Value, stack: &mut Vec<ObjId>) {
    if let Value::Obj(id) = value {
        stack.push(*id);
    }
}
