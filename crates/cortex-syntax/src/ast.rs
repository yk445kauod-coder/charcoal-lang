use crate::source::Span;

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub statements: Vec<Stmt>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub statements: Vec<Stmt>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Assign {
        target: Expr,
        value: Expr,
        span: Span,
    },
    Unpack {
        targets: Vec<Expr>,
        value: Expr,
        span: Span,
    },
    Decorated {
        decorator: Expr,
        target: Box<Stmt>,
        span: Span,
    },
    Show {
        value: Expr,
        span: Span,
    },
    If {
        branches: Vec<(Expr, Block)>,
        else_body: Option<Block>,
        span: Span,
    },
    Repeat {
        count: Expr,
        body: Block,
        span: Span,
    },
    While {
        condition: Expr,
        body: Block,
        span: Span,
    },
    For {
        name: String,
        iterable: Expr,
        body: Block,
        span: Span,
    },
    Func {
        name: String,
        params: Vec<String>,
        defaults: Vec<Option<Expr>>,
        body: Block,
        is_async: bool,
        span: Span,
    },
    Class {
        name: String,
        base: Option<String>,
        body: Block,
        span: Span,
    },
    Return {
        value: Option<Expr>,
        span: Span,
    },
    Break {
        span: Span,
    },
    Continue {
        span: Span,
    },
    Input {
        name: String,
        span: Span,
    },
    Try {
        body: Block,
        catch_name: Option<String>,
        catch_body: Block,
        span: Span,
    },
    Throw {
        value: Expr,
        span: Span,
    },
    Match {
        subject: Expr,
        arms: Vec<(MatchPattern, Block)>,
        else_body: Option<Block>,
        span: Span,
    },
    Pass {
        span: Span,
    },
    Expr {
        expr: Expr,
        span: Span,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum MatchPattern {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Null,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Null,
    Ident(String),
    List(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
        span: Span,
    },
    Await {
        value: Box<Expr>,
        span: Span,
    },
    Lambda {
        params: Vec<String>,
        defaults: Vec<Option<Expr>>,
        body: Block,
        span: Span,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
        span: Span,
    },
    Chain {
        operands: Vec<Expr>,
        ops: Vec<BinaryOp>,
        span: Span,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
        span: Span,
    },
    MethodCall {
        object: Box<Expr>,
        name: String,
        args: Vec<Expr>,
        span: Span,
    },
    Member {
        object: Box<Expr>,
        name: String,
        span: Span,
    },
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
        span: Span,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
    BitNot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Mod,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    In,
    NotIn,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}
