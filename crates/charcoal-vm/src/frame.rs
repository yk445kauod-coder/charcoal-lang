use crate::value::Value;

pub(crate) struct Frame {
    pub function: u32,
    pub ip: usize,
    pub base: usize,
    pub locals: Vec<Value>,
    pub constructor: bool,
    pub is_async: bool,
}
