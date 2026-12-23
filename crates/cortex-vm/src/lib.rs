#![forbid(unsafe_code)]

pub mod canvas;
pub mod error;
pub mod frame;
pub mod gc;
pub mod heap;
pub mod sandbox;
pub mod tensor;
pub mod value;
pub mod vm;

pub use canvas::Canvas;
pub use cortex_graphics::Graphics;
pub use error::{EXIT_CODE, RuntimeError};
pub use heap::Heap;
pub use tensor::{DType, Tensor, no_grad_active, set_no_grad};
pub use value::{DecimalValue, DictValue, FunctionValue, NativeValue, ObjId, Object, Value};
pub use vm::{
    FileStat, Host, NativeFn, ReadLineError, Vm, WebRequest, has_exit_hooks,
    install_interrupt_flag, interrupt_requested,
};
