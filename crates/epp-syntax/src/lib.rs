#![forbid(unsafe_code)]

pub mod diagnostic;
pub mod lexer;
pub mod source;
pub mod token;

pub use diagnostic::{Diagnostic, Severity};
pub use lexer::{LexOutput, lex};
pub use source::{SourceFile, SourceId, SourceMap, Span};

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
