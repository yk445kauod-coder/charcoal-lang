#![forbid(unsafe_code)]

pub mod error;
pub mod frame;
pub mod gc;
pub mod heap;
pub mod value;
pub mod vm;

pub use error::RuntimeError;
pub use heap::Heap;
pub use value::{FunctionValue, ObjId, Object, Value};
pub use vm::{Host, NativeFn, Vm};
