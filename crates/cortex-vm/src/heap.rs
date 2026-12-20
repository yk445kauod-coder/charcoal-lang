use crate::gc;
use crate::value::{ObjId, Object, Value};

#[derive(Debug, Default)]
pub struct Heap {
    slots: Vec<Option<Object>>,
    free: Vec<u32>,
    live: usize,
    bytes: usize,
}

impl Heap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn alloc(&mut self, object: Object) -> ObjId {
        self.bytes += object_size(&object);
        let id = if let Some(index) = self.free.pop() {
            self.slots[index as usize] = Some(object);
            index
        } else {
            let index = self.slots.len() as u32;
            self.slots.push(Some(object));
            index
        };
        self.live += 1;
        ObjId(id)
    }

    pub fn replace(&mut self, id: ObjId, object: Object) -> Object {
        let index = id.0 as usize;
        let old = self.slots[index].replace(object).expect("dead object");
        self.bytes = self.bytes.saturating_sub(object_size(&old));
        if let Some(new) = &self.slots[index] {
            self.bytes += object_size(new);
        }
        old
    }

    pub fn get(&self, id: ObjId) -> &Object {
        self.slots
            .get(id.0 as usize)
            .and_then(Option::as_ref)
            .unwrap_or_else(|| panic!("dead object {}", id.0))
    }

    pub fn get_mut(&mut self, id: ObjId) -> &mut Object {
        self.slots
            .get_mut(id.0 as usize)
            .and_then(Option::as_mut)
            .unwrap_or_else(|| panic!("dead object {}", id.0))
    }

    /// Mutate an object in place and update the byte accounting around it.
    pub fn mutate<R>(&mut self, id: ObjId, change: impl FnOnce(&mut Object) -> R) -> R {
        let index = id.0 as usize;
        let before = object_size(
            self.slots
                .get(index)
                .and_then(Option::as_ref)
                .unwrap_or_else(|| panic!("dead object {}", id.0)),
        );
        let result = change(
            self.slots
                .get_mut(index)
                .and_then(Option::as_mut)
                .unwrap_or_else(|| panic!("dead object {}", id.0)),
        );
        let after = object_size(
            self.slots
                .get(index)
                .and_then(Option::as_ref)
                .unwrap_or_else(|| panic!("dead object {}", id.0)),
        );
        self.bytes = self.bytes.saturating_sub(before) + after;
        result
    }

    pub fn is_alive(&self, id: ObjId) -> bool {
        self.slots.get(id.0 as usize).is_some_and(Option::is_some)
    }

    pub fn collect(&mut self, roots: &[Value]) -> usize {
        let marked = gc::mark(roots, &self.slots);
        let mut freed = 0;
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if slot.is_some() && !marked[index] {
                *slot = None;
                self.free.push(index as u32);
                self.live -= 1;
                freed += 1;
            }
        }
        self.recount();
        freed
    }

    pub fn recount(&mut self) {
        self.bytes = self.slots.iter().flatten().map(object_size).sum();
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn live(&self) -> usize {
        self.live
    }
}

pub fn object_size(object: &Object) -> usize {
    std::mem::size_of::<Object>()
        + match object {
            Object::Str(text) => text.len(),
            Object::List(items) => items.capacity() * std::mem::size_of::<Value>(),
            Object::Dict(entries) | Object::Set(entries) => entries.heap_bytes(),
            Object::Closure(closure) => closure.captures.capacity() * std::mem::size_of::<Value>(),
            Object::Class(class) => {
                class.name.len() + class.methods.capacity() * std::mem::size_of::<(String, Value)>()
            }
            Object::Instance(instance) => {
                instance.fields.capacity() * std::mem::size_of::<(String, Value)>()
            }
            Object::Function(_)
            | Object::Cell(_)
            | Object::BoundMethod(_)
            | Object::UnboundMethod(_)
            | Object::Future(_)
            | Object::Decimal(_) => 0,
            Object::Native(native) => native
                .downcast_ref::<crate::Tensor>()
                .map_or(0, |tensor| tensor.data().len() * std::mem::size_of::<f64>()),
        }
}
