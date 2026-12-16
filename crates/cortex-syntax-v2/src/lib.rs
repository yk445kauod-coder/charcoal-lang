//! Lossless, incremental front-end for Cortex.
//!
//! Phase 1a keeps the legacy tokenizer and parser semantics while building a
//! rowan token tree. The tree preserves every byte of the source, including
//! comments and whitespace. `Parse::lower_to_legacy` returns the legacy AST so
//! the runtime can switch engines without a bytecode change.

#![forbid(unsafe_code)]

pub mod ast;
pub mod db;
pub mod lexer;
pub mod parser;
pub mod syntax_kind;

pub use ast::{Block, Expression, SourceFile, Statement};
pub use db::{Db, SourceText, SyntaxDb, parse as parse_tracked};
pub use parser::{Parse, parse};
pub use syntax_kind::{CortexLanguage, SyntaxKind, SyntaxNode, SyntaxToken};
