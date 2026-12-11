#![forbid(unsafe_code)]

mod case;
mod runner;

pub use case::{Case, CaseError, load_cases};
pub use runner::{CaseResult, run_cases};
