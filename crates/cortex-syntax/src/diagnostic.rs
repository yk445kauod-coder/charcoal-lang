use serde::Serialize;

use crate::source::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub message_en: String,
    pub message_ar: String,
    pub span: Span,
    pub line: Option<u32>,
    pub hint: Option<String>,
}

impl Diagnostic {
    pub fn error(
        code: &'static str,
        message_en: impl Into<String>,
        message_ar: impl Into<String>,
        span: Span,
    ) -> Self {
        Self {
            code,
            severity: Severity::Error,
            message_en: message_en.into(),
            message_ar: message_ar.into(),
            span,
            line: None,
            hint: None,
        }
    }
}
