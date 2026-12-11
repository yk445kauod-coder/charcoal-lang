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
    Dict(Vec<(Value, Value)>),
    Function(FunctionValue),
}

#[derive(Clone, Debug, PartialEq)]
pub struct FunctionValue {
    pub proto: u32,
}
