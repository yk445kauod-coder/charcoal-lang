use crate::source::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyword {
    Show,
    If,
    Elif,
    Else,
    Then,
    Repeat,
    While,
    For,
    In,
    Func,
    Return,
    Break,
    Continue,
    True,
    False,
    Null,
    And,
    Or,
    Not,
    Use,
    Input,
    Class,
    Inherit,
    Async,
    Await,
    Try,
    Catch,
    Throw,
    Match,
    Test,
    Property,
    Lambda,
    Pass,
    Is,
    Greater,
    More,
    Less,
    Than,
    At,
    Least,
    Most,
    Equal,
    Equals,
    Each,
    Times,
    Set,
    Let,
    To,
    From,
    Be,
    Loop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Plus,
    Minus,
    Star,
    Slash,
    FloorDiv,
    Percent,
    Power,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Assign,
    Colon,
    Comma,
    Dot,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Pipe,
    Amp,
    Bang,
    AndAnd,
    OrOr,
    Semicolon,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Int(i64),
    Float(f64),
    Str(String),
    Ident(String),
    Keyword(Keyword),
    Op(Op),
    Newline,
    Indent,
    Dedent,
    Eof,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

impl Token {
    pub fn new(kind: TokenKind, span: Span) -> Self {
        Self { kind, span }
    }
}
