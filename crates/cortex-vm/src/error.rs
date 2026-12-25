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

const KNOWN_CODES: &[&str] = &[
    "CTX000", "CTX001", "CTX002", "CTX003", "CTX100", "CTX201", "CTX202", "CTX203", "CTX204",
    "CTX301", "CTX302", "CTX303", "CTX304", "CTX305", "CTX306", "CTX307", "CTX308", "CTX309",
    "CTX310", "CTX311", "CTX312", "CTX313", "CTX314", "CTX315", "CTX316", "CTX399", "CTX900",
    "CTX901", "CTX902", "CTX903",
];

/// Returns the canonical static code for `code`, so a re-thrown error keeps the
/// code it was caught with instead of collapsing into `CTX307`.
pub fn known_code(code: &str) -> Option<&'static str> {
    KNOWN_CODES.iter().copied().find(|known| *known == code)
}

/// Code a `throw` may carry. `CTX000` is the process exit sentinel, so a
/// program must not forge it: `throw "CTX000:42"` is a normal `CTX307`.
pub fn throw_code(code: &str) -> Option<&'static str> {
    known_code(code).filter(|code| *code != EXIT_CODE)
}

/// Stable family name for an error code, so programs dispatch on a type-like
/// kind (`ValueError`, `TypeError`, ...) instead of matching message text.
pub fn kind_for_code(code: &str) -> &'static str {
    match code {
        "CTX201" | "CTX202" | "CTX203" | "CTX301" | "CTX305" | "CTX315" | "CTX316" => "ValueError",
        "CTX302" => "TypeError",
        "CTX304" => "IndexError",
        "CTX308" => "CancelledError",
        "CTX310" => "MemoryError",
        "CTX312" => "RecursionError",
        "CTX313" => "TimeoutError",
        "CTX314" => "OverflowError",
        _ => "RuntimeError",
    }
}
