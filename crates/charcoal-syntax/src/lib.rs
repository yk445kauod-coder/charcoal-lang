#![forbid(unsafe_code)]

pub mod ast;
pub mod diagnostic;
pub mod format;
pub mod lexer;
pub mod parser;
pub mod source;
pub mod token;

pub use ast::{BinaryOp, Block, Expr, Program, Stmt, UnaryOp};
pub use diagnostic::{Diagnostic, Severity};
pub use format::format_source;
pub use lexer::{LexOutput, lex};
pub use parser::{ParseOutput, parse};
pub use source::{SourceFile, SourceId, SourceMap, Span};

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
