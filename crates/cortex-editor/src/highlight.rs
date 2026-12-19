use serde::{Deserialize, Serialize};

use crate::Buffer;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TokenClass {
    Keyword,
    String,
    Number,
    Ident,
    Operator,
    Punctuation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighlightSpan {
    pub start: usize,
    pub end: usize,
    pub class: TokenClass,
}

/// Per-line highlight cache. Editing line N invalidates only line N, so a
/// render of the other lines does not re-lex the file.
#[derive(Clone, Debug, Default)]
pub struct Highlighter {
    cache: Vec<Option<Vec<HighlightSpan>>>,
    lex_calls: usize,
}

impl Highlighter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn lex_calls(&self) -> usize {
        self.lex_calls
    }

    pub fn invalidate(&mut self, buffer: &Buffer, line: usize) {
        self.cache.resize(buffer.len_lines(), None);
        if line < self.cache.len() {
            self.cache[line] = None;
        }
    }

    pub fn line_spans(&mut self, buffer: &Buffer, line: usize) -> Vec<HighlightSpan> {
        if line >= buffer.len_lines() {
            return Vec::new();
        }
        self.cache.resize(buffer.len_lines(), None);
        if let Some(Some(spans)) = self.cache.get(line) {
            return spans.clone();
        }
        let text = buffer.line(line);
        self.lex_calls += 1;
        let output = cortex_syntax::lex(&text, 0);
        let spans: Vec<HighlightSpan> = output
            .tokens
            .into_iter()
            .filter_map(|token| {
                let start = text[..token.span.start as usize].chars().count();
                let end = text[..token.span.end as usize].chars().count();
                let class = match token.kind {
                    cortex_syntax::token::TokenKind::Keyword(_) => TokenClass::Keyword,
                    cortex_syntax::token::TokenKind::Str(_)
                    | cortex_syntax::token::TokenKind::FStr(_) => TokenClass::String,
                    cortex_syntax::token::TokenKind::Int(_)
                    | cortex_syntax::token::TokenKind::MinMagnitude
                    | cortex_syntax::token::TokenKind::Float(_) => TokenClass::Number,
                    cortex_syntax::token::TokenKind::Ident(_) => TokenClass::Ident,
                    cortex_syntax::token::TokenKind::Op(_) => TokenClass::Operator,
                    cortex_syntax::token::TokenKind::Newline
                    | cortex_syntax::token::TokenKind::Indent
                    | cortex_syntax::token::TokenKind::Dedent
                    | cortex_syntax::token::TokenKind::Eof => return None,
                };
                (end > start).then_some(HighlightSpan { start, end, class })
            })
            .collect();
        self.cache[line] = Some(spans.clone());
        spans
    }
}
