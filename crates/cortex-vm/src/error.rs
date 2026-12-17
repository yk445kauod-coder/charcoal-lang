use crate::value::Value;

/// Sentinel error code raised by `exit(code)` to stop the program.
pub const EXIT_CODE: &str = "CTX000";

#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeError {
    pub code: &'static str,
    pub message_en: String,
    pub message_ar: String,
    pub line: u32,
    pub column: u32,
    pub stack: Vec<String>,
    pub payload: Option<Value>,
}

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {} (line {})", self.code, self.message_en, self.line)
    }
}

impl std::error::Error for RuntimeError {}
