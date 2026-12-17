use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::ops::{Deref, DerefMut};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Obj(ObjId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ObjId(pub u32);

#[derive(Clone, Debug, PartialEq)]
pub enum Object {
    Str(String),
    List(Vec<Value>),
    Dict(DictValue),
    Function(FunctionValue),
    Closure(ClosureValue),
    Cell(Value),
    Class(ClassValue),
    Instance(InstanceValue),
    BoundMethod(BoundMethodValue),
    Future(FutureValue),
}

/// Insertion-ordered dictionary with a lazy lookup index.
///
/// The index is built on the first hashable lookup and invalidated whenever
/// entries are mutated. Non-hashable keys (lists and dictionaries) fall back to
/// a linear scan so structural equality keeps working.
const INDEX_THRESHOLD: usize = 16;

#[derive(Clone, Default)]
pub struct DictValue {
    entries: Vec<(Value, Value)>,
    index: RefCell<Option<HashMap<u64, Vec<usize>>>>,
}

impl DictValue {
    pub fn new(entries: Vec<(Value, Value)>) -> Self {
        Self {
            entries,
            index: RefCell::new(None),
        }
    }

    pub fn find_index<H, E>(&self, key: Value, hash: H, equal: E) -> Option<usize>
    where
        H: Fn(Value) -> Option<u64>,
        E: Fn(Value, Value) -> bool,
    {
        if self.entries.len() <= INDEX_THRESHOLD {
            return self
                .entries
                .iter()
                .position(|(candidate, _)| equal(*candidate, key));
        }
        let key_hash = hash(key);
        self.find_index_hashed(key, key_hash, &hash, equal)
    }

    fn find_index_hashed<H, E>(
        &self,
        key: Value,
        key_hash: Option<u64>,
        hash: &H,
        equal: E,
    ) -> Option<usize>
    where
        H: Fn(Value) -> Option<u64>,
        E: Fn(Value, Value) -> bool,
    {
        if self.entries.len() <= INDEX_THRESHOLD {
            return self
                .entries
                .iter()
                .position(|(candidate, _)| equal(*candidate, key));
        }
        let Some(key_hash) = key_hash else {
            return self
                .entries
                .iter()
                .position(|(candidate, _)| equal(*candidate, key));
        };
        let mut index = self.index.borrow_mut();
        let map = index.get_or_insert_with(|| {
            let mut map: HashMap<u64, Vec<usize>> = HashMap::with_capacity(self.entries.len());
            for (position, (candidate, _)) in self.entries.iter().enumerate() {
                if let Some(candidate_hash) = hash(*candidate) {
                    map.entry(candidate_hash).or_default().push(position);
                }
            }
            map
        });
        map.get(&key_hash).and_then(|positions| {
            positions
                .iter()
                .copied()
                .find(|position| equal(self.entries[*position].0, key))
        })
    }

    pub fn insert<H, E>(&mut self, key: Value, value: Value, hash: H, equal: E)
    where
        H: Fn(Value) -> Option<u64>,
        E: Fn(Value, Value) -> bool,
    {
        let key_hash = hash(key);
        if let Some(position) = self.find_index_hashed(key, key_hash, &hash, equal) {
            self.set_value(position, value);
        } else {
            self.push_with_hash(key, value, key_hash);
        }
    }

    pub fn set_value(&mut self, position: usize, value: Value) {
        self.entries[position].1 = value;
    }

    pub fn push_with_hash(&mut self, key: Value, value: Value, key_hash: Option<u64>) {
        let position = self.entries.len();
        self.entries.push((key, value));
        if let (Some(hash), Some(map)) = (key_hash, self.index.get_mut().as_mut()) {
            map.entry(hash).or_default().push(position);
        }
    }

    pub fn heap_bytes(&self) -> usize {
        let entries = self.entries.capacity() * std::mem::size_of::<(Value, Value)>();
        let index = self.index.borrow();
        let index_bytes = index.as_ref().map_or(0, |map| {
            map.capacity() * std::mem::size_of::<(u64, Vec<usize>)>()
                + map
                    .values()
                    .map(|positions| positions.capacity() * std::mem::size_of::<usize>())
                    .sum::<usize>()
        });
        entries + index_bytes
    }
}

impl From<Vec<(Value, Value)>> for DictValue {
    fn from(entries: Vec<(Value, Value)>) -> Self {
        Self::new(entries)
    }
}

impl fmt::Debug for DictValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(&self.entries).finish()
    }
}

impl PartialEq for DictValue {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl Deref for DictValue {
    type Target = Vec<(Value, Value)>;

    fn deref(&self) -> &Self::Target {
        &self.entries
    }
}

impl DerefMut for DictValue {
    fn deref_mut(&mut self) -> &mut Self::Target {
        *self.index.get_mut() = None;
        &mut self.entries
    }
}

impl<'a> IntoIterator for &'a DictValue {
    type Item = &'a (Value, Value);
    type IntoIter = std::slice::Iter<'a, (Value, Value)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter()
    }
}

impl IntoIterator for DictValue {
    type Item = (Value, Value);
    type IntoIter = std::vec::IntoIter<(Value, Value)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FunctionValue {
    pub proto: u32,
    pub is_async: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClosureValue {
    pub proto: u32,
    pub is_async: bool,
    pub captures: Vec<Value>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FutureState {
    Pending,
    Fulfilled(Value),
    Rejected(Value),
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FutureValue {
    pub state: FutureState,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClassValue {
    pub name: String,
    pub base: Option<ObjId>,
    pub methods: Vec<(String, Value)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InstanceValue {
    pub class: ObjId,
    pub fields: Vec<(String, Value)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BoundMethodValue {
    pub receiver: ObjId,
    pub method: Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int_hash(value: Value) -> Option<u64> {
        match value {
            Value::Int(value) => Some(value as u64),
            _ => None,
        }
    }

    #[test]
    fn dict_index_is_lazy_and_invalidated_by_mutation() {
        let entries = (0..20)
            .map(|value| (Value::Int(value), Value::Int(value * 10)))
            .collect();
        let mut dict = DictValue::new(entries);
        assert!(dict.index.borrow().is_none());
        assert_eq!(
            dict.find_index(Value::Int(2), int_hash, |a, b| a == b),
            Some(2)
        );
        assert!(dict.index.borrow().is_some());
        dict.push((Value::Int(99), Value::Int(990)));
        assert!(dict.index.borrow().is_none());
        assert_eq!(
            dict.find_index(Value::Int(99), int_hash, |a, b| a == b),
            Some(20)
        );
    }
}
