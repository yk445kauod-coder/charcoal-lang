use crate::gc;
use crate::value::{ObjId, Object, Value};

#[derive(Debug, Default)]
pub struct Heap {
    slots: Vec<Option<Object>>,
    free: Vec<u32>,
    live: usize,
}

impl Heap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn alloc(&mut self, object: Object) -> ObjId {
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
        freed
    }

    pub fn live(&self) -> usize {
        self.live
    }
}
