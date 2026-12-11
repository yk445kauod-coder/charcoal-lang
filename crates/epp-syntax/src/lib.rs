#![forbid(unsafe_code)]

pub mod diagnostic;
pub mod source;

pub use diagnostic::{Diagnostic, Severity};
pub use source::{SourceFile, SourceId, SourceMap, Span};

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
