#![forbid(unsafe_code)]

pub mod gc;
pub mod heap;
pub mod value;

pub use heap::Heap;
pub use value::{FunctionValue, ObjId, Object, Value};
