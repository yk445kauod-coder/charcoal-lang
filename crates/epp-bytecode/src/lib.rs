#![forbid(unsafe_code)]

pub mod module;
pub mod op;
pub mod verifier;

pub use module::{FunctionProto, Module, deserialize, serialize};
pub use op::{Constant, Op};
pub use verifier::verify;
