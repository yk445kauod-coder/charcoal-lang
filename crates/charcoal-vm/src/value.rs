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
    Closure(ClosureValue),
    Cell(Value),
    Class(ClassValue),
    Instance(InstanceValue),
    BoundMethod(BoundMethodValue),
    Future(FutureValue),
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
