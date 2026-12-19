#![forbid(unsafe_code)]

mod resolve;

pub use resolve::{ResolveOutput, resolve, resolve_with_known, resolve_with_known_source};
