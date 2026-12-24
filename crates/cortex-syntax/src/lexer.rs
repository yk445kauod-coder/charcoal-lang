use crate::diagnostic::Diagnostic;
use crate::source::{SourceId, Span};
use crate::token::{FStrPart, Keyword, Op, Token, TokenKind};

#[derive(Clone, Debug, Default)]
pub struct LexOutput {
    pub tokens: Vec<Token>,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn lex(source: &str, source_id: SourceId) -> LexOutput {
    let mut lexer = Lexer {
        source,
        source_id,
        pos: if source.starts_with('\u{FEFF}') {
            '\u{FEFF}'.len_utf8()
        } else {
            0
        },
        indents: vec![0],
        brace_depth: 0,
        paren_depth: 0,
        continuation: false,
        tokens: Vec::new(),
        diagnostics: Vec::new(),
    };
    lexer.run();
    LexOutput {
        tokens: lexer.tokens,
        diagnostics: lexer.diagnostics,
    }
}

struct Lexer<'a> {
    source: &'a str,
    source_id: SourceId,
    pos: usize,
    indents: Vec<usize>,
    brace_depth: usize,
    paren_depth: usize,
    continuation: bool,
    tokens: Vec<Token>,
    diagnostics: Vec<Diagnostic>,
}

impl Lexer<'_> {
    fn run(&mut self) {
        let bytes = self.source.as_bytes();
        while self.pos < bytes.len() {
            let line_start = self.pos;
            let raw_end = self.source[self.pos..]
                .char_indices()
                .find(|(_, ch)| matches!(ch, '\n' | '\u{2028}' | '\u{2029}'))
                .map(|(offset, _)| self.pos + offset)
                .unwrap_or(bytes.len());
            let terminator_len = if raw_end < bytes.len() {
                self.source[raw_end..]
                    .chars()
                    .next()
                    .map(char::len_utf8)
                    .unwrap_or(0)
            } else {
                0
            };
            let line_end = if raw_end > line_start && bytes[raw_end - 1] == b'\r' {
                raw_end - 1
            } else {
                raw_end
            };
            let line = &self.source[line_start..line_end];
            let (width, content_start, mixed) = measure_indent(line);
            let content = &line[content_start..];
            if content.is_empty() || content.starts_with('#') {
                self.pos = raw_end + terminator_len;
                continue;
            }
            if mixed && self.brace_depth == 0 && self.paren_depth == 0 {
                self.diagnostics.push(Diagnostic::error(
                    "CTX001",
                    "mixed tabs and spaces in indentation",
                    "خلط بين المسافات والتبويب في الإزاحة",
                    Span {
                        source: self.source_id,
                        start: line_start as u32,
                        end: (line_start + content_start) as u32,
                    },
                ));
            }
            let continued_from_previous = self.continuation;
            self.continuation = false;
            if self.paren_depth == 0 && !continued_from_previous {
                self.apply_indent(width, line_start);
            }
            let mut cursor = line_start + content_start;
            let mut consumed_past_line = false;
            while cursor < line_end {
                let ch = self.source[cursor..].chars().next().unwrap();
                if ch == ' ' || ch == '\t' {
                    cursor += ch.len_utf8();
                    continue;
                }
                if ch == '#' {
                    break;
                }
                cursor = self.token_at(cursor, line_end);
                if cursor > line_end {
                    consumed_past_line = true;
                    break;
                }
            }
            if consumed_past_line {
                let trailing_end = self.source[cursor..]
                    .char_indices()
                    .find(|(_, ch)| matches!(ch, '\n' | '\u{2028}' | '\u{2029}'))
                    .map(|(offset, _)| cursor + offset)
                    .unwrap_or(self.source.len());
                if !self.source[cursor..trailing_end].trim().is_empty() {
                    self.continuation = true;
                }
                self.pos = cursor;
                continue;
            }
            if self.paren_depth == 0 {
                self.continuation = self.line_continues();
                if !self.continuation {
                    self.tokens.push(Token::new(
                        TokenKind::Newline,
                        Span {
                            source: self.source_id,
                            start: raw_end as u32,
                            end: (raw_end + terminator_len) as u32,
                        },
                    ));
                }
            }
            self.pos = raw_end + terminator_len;
        }
        while self.indents.len() > 1 {
            self.indents.pop();
            self.tokens.push(Token::new(
                TokenKind::Dedent,
                Span {
                    source: self.source_id,
                    start: self.source.len() as u32,
                    end: self.source.len() as u32,
                },
            ));
        }
        self.tokens.push(Token::new(
            TokenKind::Eof,
            Span {
                source: self.source_id,
                start: self.source.len() as u32,
                end: self.source.len() as u32,
            },
        ));
    }

    fn apply_indent(&mut self, width: usize, line_start: usize) {
        let current = *self.indents.last().unwrap();
        if width > current {
            self.indents.push(width);
            self.tokens.push(Token::new(
                TokenKind::Indent,
                Span {
                    source: self.source_id,
                    start: line_start as u32,
                    end: line_start as u32,
                },
            ));
        } else if width < current {
            while width < *self.indents.last().unwrap() {
                self.indents.pop();
                self.tokens.push(Token::new(
                    TokenKind::Dedent,
                    Span {
                        source: self.source_id,
                        start: line_start as u32,
                        end: line_start as u32,
                    },
                ));
            }
            if width != *self.indents.last().unwrap() && self.brace_depth == 0 {
                self.diagnostics.push(Diagnostic::error(
                    "CTX001",
                    "unindent does not match any outer level",
                    "الإزاحة لا تطابق أي مستوى خارجي",
                    Span {
                        source: self.source_id,
                        start: line_start as u32,
                        end: line_start as u32,
                    },
                ));
            }
        }
    }

    fn token_at(&mut self, start: usize, line_end: usize) -> usize {
        let ch = self.source[start..].chars().next().unwrap();
        if ch == 'f' && self.source[start..].starts_with("f\"\"\"") {
            return self.fstring_multiline_token(start);
        }
        if ch == 'f' && self.source[start..].starts_with("f\"") {
            return self.fstring_token(start, line_end);
        }
        if ch == '"' {
            if self.source[start..].starts_with("\"\"\"") {
                return self.multiline_string_token(start);
            }
            return self.string_token(start, line_end);
        }
        if ch.is_ascii_digit() {
            return self.number_token(start, line_end);
        }
        if ch == '_' || ch.is_alphabetic() {
            return self.ident_token(start, line_end);
        }
        self.operator_token(start, line_end)
    }

    /// Reads exactly `count` hex digits starting at `from` and returns the
    /// decoded character plus the cursor just past the digits.
    fn hex_escape(&self, from: usize, line_end: usize, count: usize) -> Option<(char, usize)> {
        if from >= line_end {
            return None;
        }
        let mut value = 0u32;
        let mut cursor = from;
        for _ in 0..count {
            let ch = self.source[cursor..line_end].chars().next()?;
            let digit = ch.to_digit(16)?;
            value = value * 16 + digit;
            cursor += ch.len_utf8();
        }
        let ch = char::from_u32(value)?;
        Some((ch, cursor))
    }

    /// Parses the `{...}` form of a `\u` escape; `from` points at the `{`.
    fn braced_unicode_escape(&self, from: usize, line_end: usize) -> Option<(char, usize)> {
        let rest = &self.source[from..line_end];
        let close = rest.find('}')?;
        let digits = &rest[1..close];
        if digits.is_empty() || digits.len() > 6 || !digits.chars().all(|ch| ch.is_ascii_hexdigit())
        {
            return None;
        }
        let value = u32::from_str_radix(digits, 16).ok()?;
        let ch = char::from_u32(value)?;
        Some((ch, from + close + 1))
    }

    fn invalid_escape(&mut self, start: usize, end: usize, prefix: &str, expected: &str) {
        self.diagnostics.push(Diagnostic::error(
            "CTX001",
            format!("invalid {prefix} escape in string literal: expected {expected}"),
            format!("تسلسل {prefix} غير صالح في النص: المتوقع {expected}"),
            Span {
                source: self.source_id,
                start: start as u32,
                end: end as u32,
            },
        ));
    }

    fn multiline_string_token(&mut self, start: usize) -> usize {
        let content_start = start + 3;
        let Some(close) = self.source[content_start..].find("\"\"\"") else {
            self.diagnostics.push(Diagnostic::error(
                "CTX001",
                "unterminated multiline string",
                "نص متعدد الأسطر غير مغلق",
                Span {
                    source: self.source_id,
                    start: start as u32,
                    end: self.source.len() as u32,
                },
            ));
            return self.source.len();
        };
        let close = content_start + close;
        let end = close + 3;
        let value = self.source[content_start..close].to_string();
        self.tokens.push(Token::new(
            TokenKind::Str(value),
            Span {
                source: self.source_id,
                start: start as u32,
                end: end as u32,
            },
        ));
        end
    }

    fn line_continues(&self) -> bool {
        let Some(token) = self.tokens.iter().rev().find(|token| {
            !matches!(
                token.kind,
                TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent
            )
        }) else {
            return false;
        };
        match &token.kind {
            TokenKind::Op(op) => matches!(
                op,
                Op::Plus
                    | Op::Minus
                    | Op::Star
                    | Op::Slash
                    | Op::FloorDiv
                    | Op::Percent
                    | Op::Power
                    | Op::EqEq
                    | Op::NotEq
                    | Op::Lt
                    | Op::Le
                    | Op::Gt
                    | Op::Ge
                    | Op::AndAnd
                    | Op::OrOr
                    | Op::Comma
                    | Op::Dot
                    | Op::Assign
                    | Op::PlusAssign
                    | Op::MinusAssign
                    | Op::StarAssign
                    | Op::SlashAssign
                    | Op::FloorDivAssign
                    | Op::PercentAssign
                    | Op::PowerAssign
                    | Op::AmpAssign
                    | Op::PipeAssign
                    | Op::CaretAssign
                    | Op::ShlAssign
                    | Op::ShrAssign
            ),
            TokenKind::Keyword(keyword) => matches!(
                keyword,
                Keyword::And
                    | Keyword::Or
                    | Keyword::Not
                    | Keyword::In
                    | Keyword::Is
                    | Keyword::To
                    | Keyword::From
                    | Keyword::At
                    | Keyword::Than
                    | Keyword::Greater
                    | Keyword::More
                    | Keyword::Less
                    | Keyword::Least
                    | Keyword::Most
                    | Keyword::Equal
                    | Keyword::Equals
            ),
            _ => false,
        }
    }

    fn fstring_multiline_token(&mut self, start: usize) -> usize {
        let content_start = start + 4;
        let Some(close) = self.source[content_start..].find("\"\"\"") else {
            self.diagnostics.push(Diagnostic::error(
                "CTX001",
                "unterminated multiline f-string",
                "نص منسق متعدد الأسطر غير مغلق",
                Span {
                    source: self.source_id,
                    start: start as u32,
                    end: self.source.len() as u32,
                },
            ));
            return self.source.len();
        };
        let close = content_start + close;
        let end = close + 3;
        let raw = &self.source[content_start..close];
        let kind = self.fstring_kind(raw, content_start as u32);
        self.tokens.push(Token::new(
            kind,
            Span {
                source: self.source_id,
                start: start as u32,
                end: end as u32,
            },
        ));
        end
    }

    fn fstring_kind(&mut self, raw: &str, base: u32) -> TokenKind {
        let (parts, unclosed) = parse_fstring_parts(raw, base);
        if let Some(offset) = unclosed {
            self.diagnostics.push(Diagnostic::error(
                "CTX002",
                "unterminated interpolation in f-string",
                "تعبير غير مغلق داخل النص المنسق",
                Span {
                    source: self.source_id,
                    start: offset,
                    end: offset + 1,
                },
            ));
        }
        TokenKind::FStr(parts)
    }

    fn fstring_token(&mut self, start: usize, line_end: usize) -> usize {
        let content_start = start + 2;
        let mut cursor = content_start;
        while cursor < line_end {
            let ch = self.source[cursor..].chars().next().unwrap();
            if ch == '\\' {
                cursor += 1;
                if cursor < line_end {
                    let escaped = self.source[cursor..].chars().next().unwrap();
                    cursor += escaped.len_utf8();
                }
                continue;
            }
            if ch == '"' {
                let raw = &self.source[content_start..cursor];
                cursor += 1;
                let kind = self.fstring_kind(raw, content_start as u32);
                self.tokens.push(Token::new(
                    kind,
                    Span {
                        source: self.source_id,
                        start: start as u32,
                        end: cursor as u32,
                    },
                ));
                return cursor;
            }
            cursor += ch.len_utf8();
        }
        self.diagnostics.push(Diagnostic::error(
            "CTX001",
            "unterminated f-string",
            "نص منسق غير مغلق",
            Span {
                source: self.source_id,
                start: start as u32,
                end: line_end as u32,
            },
        ));
        self.tokens.push(Token::new(
            TokenKind::FStr(
                parse_fstring_parts(&self.source[content_start..line_end], content_start as u32).0,
            ),
            Span {
                source: self.source_id,
                start: start as u32,
                end: line_end as u32,
            },
        ));
        line_end
    }

    fn string_token(&mut self, start: usize, line_end: usize) -> usize {
        let mut cursor = start + 1;
        let mut value = String::new();
        while cursor < line_end {
            let ch = self.source[cursor..].chars().next().unwrap();
            if ch == '"' {
                cursor += 1;
                self.tokens.push(Token::new(
                    TokenKind::Str(value),
                    Span {
                        source: self.source_id,
                        start: start as u32,
                        end: cursor as u32,
                    },
                ));
                return cursor;
            }
            if ch == '\\' {
                let escape_start = cursor;
                cursor += 1;
                if cursor >= line_end {
                    break;
                }
                let escaped = self.source[cursor..].chars().next().unwrap();
                match escaped {
                    'n' => {
                        value.push('\n');
                        cursor += 1;
                    }
                    't' => {
                        value.push('\t');
                        cursor += 1;
                    }
                    'r' => {
                        value.push('\r');
                        cursor += 1;
                    }
                    '0' => {
                        value.push('\0');
                        cursor += 1;
                    }
                    'a' => {
                        value.push('\u{07}');
                        cursor += 1;
                    }
                    '\\' => {
                        value.push('\\');
                        cursor += 1;
                    }
                    '"' => {
                        value.push('"');
                        cursor += 1;
                    }
                    '\'' => {
                        value.push('\'');
                        cursor += 1;
                    }
                    'x' => match self.hex_escape(cursor + 1, line_end, 2) {
                        Some((ch, next)) => {
                            value.push(ch);
                            cursor = next;
                        }
                        None => {
                            self.invalid_escape(escape_start, cursor + 1, "\\x", "two hex digits");
                            cursor += 1;
                        }
                    },
                    'u' => {
                        let rest = &self.source[cursor + 1..line_end];
                        if rest.starts_with('{') {
                            match self.braced_unicode_escape(cursor + 1, line_end) {
                                Some((ch, next)) => {
                                    value.push(ch);
                                    cursor = next;
                                }
                                None => {
                                    self.invalid_escape(
                                        escape_start,
                                        cursor + 1,
                                        "\\u",
                                        "1 to 6 hex digits inside braces",
                                    );
                                    cursor += 1;
                                }
                            }
                        } else {
                            match self.hex_escape(cursor + 1, line_end, 4) {
                                Some((ch, next)) => {
                                    value.push(ch);
                                    cursor = next;
                                }
                                None => {
                                    self.invalid_escape(
                                        escape_start,
                                        cursor + 1,
                                        "\\u",
                                        "four hex digits or {1-6 hex digits}",
                                    );
                                    cursor += 1;
                                }
                            }
                        }
                    }
                    other => {
                        let mut shown = String::new();
                        shown.push(other);
                        self.diagnostics.push(Diagnostic::error(
                            "CTX001",
                            format!("unknown escape sequence '\\{shown}' in string literal"),
                            format!("تسلسل هروب غير معروف '\\{shown}' في النص"),
                            Span {
                                source: self.source_id,
                                start: escape_start as u32,
                                end: (cursor + other.len_utf8()) as u32,
                            },
                        ));
                        cursor += other.len_utf8();
                    }
                }
                continue;
            }
            value.push(ch);
            cursor += ch.len_utf8();
        }
        self.diagnostics.push(Diagnostic::error(
            "CTX001",
            "unterminated string",
            "نص غير مغلق",
            Span {
                source: self.source_id,
                start: start as u32,
                end: line_end as u32,
            },
        ));
        line_end
    }

    fn number_token(&mut self, start: usize, line_end: usize) -> usize {
        let mut cursor = start;
        let mut text = String::new();
        let mut is_float = false;

        if self.source.as_bytes().get(start) == Some(&b'0') && start + 1 < line_end {
            let radix = match self.source.as_bytes()[start + 1] {
                b'x' | b'X' => Some(16u32),
                b'b' | b'B' => Some(2u32),
                b'o' | b'O' => Some(8u32),
                _ => None,
            };
            if let Some(radix) = radix {
                cursor = start + 2;
                let mut digits = String::new();
                let mut invalid = false;
                while cursor < line_end {
                    let ch = self.source[cursor..].chars().next().unwrap();
                    if ch == '_' {
                        cursor += 1;
                    } else if ch.is_digit(radix) {
                        digits.push(ch);
                        cursor += 1;
                    } else {
                        if ch.is_ascii_alphanumeric() {
                            invalid = true;
                            while cursor < line_end {
                                let ch = self.source[cursor..].chars().next().unwrap();
                                if ch.is_ascii_alphanumeric() || ch == '_' {
                                    cursor += 1;
                                } else {
                                    break;
                                }
                            }
                        }
                        break;
                    }
                }
                let kind = if invalid || digits.is_empty() {
                    self.bad_number(start, cursor);
                    TokenKind::Int(0)
                } else {
                    match i64::from_str_radix(&digits, radix) {
                        Ok(value) => TokenKind::Int(value),
                        Err(_) => {
                            self.bad_number(start, cursor);
                            TokenKind::Int(0)
                        }
                    }
                };
                self.tokens.push(Token::new(
                    kind,
                    Span {
                        source: self.source_id,
                        start: start as u32,
                        end: cursor as u32,
                    },
                ));
                return cursor;
            }
        }

        while cursor < line_end {
            let ch = self.source[cursor..].chars().next().unwrap();
            if ch.is_ascii_digit() {
                text.push(ch);
                cursor += 1;
            } else if ch == '_' {
                cursor += 1;
            } else {
                break;
            }
        }
        if cursor + 1 < line_end
            && self.source.as_bytes()[cursor] == b'.'
            && self.source.as_bytes()[cursor + 1].is_ascii_digit()
        {
            is_float = true;
            text.push('.');
            cursor += 1;
            while cursor < line_end {
                let ch = self.source[cursor..].chars().next().unwrap();
                if ch.is_ascii_digit() {
                    text.push(ch);
                    cursor += 1;
                } else if ch == '_' {
                    cursor += 1;
                } else {
                    break;
                }
            }
        }
        let mut invalid_exponent = false;
        if cursor < line_end {
            let ch = self.source[cursor..].chars().next().unwrap();
            if ch == 'e' || ch == 'E' {
                let mut probe = cursor + 1;
                let mut sign = None;
                if probe < line_end {
                    let candidate = self.source[probe..].chars().next().unwrap();
                    if candidate == '+' || candidate == '-' {
                        sign = Some(candidate);
                        probe += 1;
                    }
                }
                if probe < line_end
                    && self.source[probe..]
                        .chars()
                        .next()
                        .unwrap()
                        .is_ascii_digit()
                {
                    is_float = true;
                    text.push('e');
                    if let Some(sign) = sign {
                        text.push(sign);
                    }
                    cursor = probe;
                    while cursor < line_end {
                        let ch = self.source[cursor..].chars().next().unwrap();
                        if ch.is_ascii_digit() {
                            text.push(ch);
                            cursor += 1;
                        } else if ch == '_' {
                            cursor += 1;
                        } else {
                            break;
                        }
                    }
                } else {
                    self.bad_number(start, probe);
                    cursor = probe;
                    invalid_exponent = true;
                }
            }
        }
        let kind = if invalid_exponent {
            TokenKind::Int(0)
        } else if is_float {
            match text.parse::<f64>() {
                Ok(value) => TokenKind::Float(value),
                Err(_) => {
                    self.bad_number(start, cursor);
                    TokenKind::Float(0.0)
                }
            }
        } else {
            match text.parse::<i64>() {
                Ok(value) => TokenKind::Int(value),
                Err(_) if text == "9223372036854775808" => TokenKind::MinMagnitude,
                Err(_) => {
                    self.bad_number(start, cursor);
                    TokenKind::Int(0)
                }
            }
        };
        self.tokens.push(Token::new(
            kind,
            Span {
                source: self.source_id,
                start: start as u32,
                end: cursor as u32,
            },
        ));
        cursor
    }

    fn bad_number(&mut self, start: usize, end: usize) {
        self.diagnostics.push(Diagnostic::error(
            "CTX001",
            "invalid number",
            "رقم غير صالح",
            Span {
                source: self.source_id,
                start: start as u32,
                end: end as u32,
            },
        ));
    }

    fn ident_token(&mut self, start: usize, line_end: usize) -> usize {
        let mut cursor = start;
        while cursor < line_end {
            let ch = self.source[cursor..].chars().next().unwrap();
            if ch == '_' || ch.is_alphanumeric() {
                cursor += ch.len_utf8();
            } else {
                break;
            }
        }
        let text = &self.source[start..cursor];
        let kind = keyword(text)
            .map(TokenKind::Keyword)
            .unwrap_or_else(|| TokenKind::Ident(text.to_string()));
        self.tokens.push(Token::new(
            kind,
            Span {
                source: self.source_id,
                start: start as u32,
                end: cursor as u32,
            },
        ));
        cursor
    }

    fn operator_token(&mut self, start: usize, line_end: usize) -> usize {
        let rest = &self.source[start..line_end];
        for (text, hint) in [
            ("===", " '===' is not an operator; use '=='"),
            ("/*", " block comments are not supported; use '#'"),
            (
                "->",
                " '->' is not an operator; declare a named function or a closure",
            ),
        ] {
            if rest.starts_with(text) {
                self.diagnostics.push(Diagnostic::error(
                    "CTX001",
                    format!("unexpected character {text:?}{hint}"),
                    "رمز غير متوقع",
                    Span {
                        source: self.source_id,
                        start: start as u32,
                        end: (start + text.len()) as u32,
                    },
                ));
                return start + text.len();
            }
        }
        let (op, width) = if rest.starts_with("**=") {
            (Op::PowerAssign, 3)
        } else if rest.starts_with("//=") {
            (Op::FloorDivAssign, 3)
        } else if rest.starts_with("<<=") {
            (Op::ShlAssign, 3)
        } else if rest.starts_with(">>=") {
            (Op::ShrAssign, 3)
        } else if rest.starts_with("+=") {
            (Op::PlusAssign, 2)
        } else if rest.starts_with("-=") {
            (Op::MinusAssign, 2)
        } else if rest.starts_with("*=") {
            (Op::StarAssign, 2)
        } else if rest.starts_with("/=") {
            (Op::SlashAssign, 2)
        } else if rest.starts_with("%=") {
            (Op::PercentAssign, 2)
        } else if rest.starts_with("&=") {
            (Op::AmpAssign, 2)
        } else if rest.starts_with("|=") {
            (Op::PipeAssign, 2)
        } else if rest.starts_with("^=") {
            (Op::CaretAssign, 2)
        } else if rest.starts_with("**") {
            (Op::Power, 2)
        } else if rest.starts_with("//") {
            (Op::FloorDiv, 2)
        } else if rest.starts_with("==") {
            (Op::EqEq, 2)
        } else if rest.starts_with("!=") {
            (Op::NotEq, 2)
        } else if rest.starts_with("<<") {
            (Op::Shl, 2)
        } else if rest.starts_with(">>") {
            (Op::Shr, 2)
        } else if rest.starts_with("<=") {
            (Op::Le, 2)
        } else if rest.starts_with(">=") {
            (Op::Ge, 2)
        } else if rest.starts_with("&&") {
            (Op::AndAnd, 2)
        } else if rest.starts_with("||") {
            (Op::OrOr, 2)
        } else {
            let ch = rest.chars().next().unwrap();
            let op = match ch {
                '+' => Op::Plus,
                '-' => Op::Minus,
                '*' => Op::Star,
                '/' => Op::Slash,
                '%' => Op::Percent,
                '<' => Op::Lt,
                '>' => Op::Gt,
                '=' => Op::Assign,
                ':' => Op::Colon,
                ',' => Op::Comma,
                '.' => Op::Dot,
                '(' => Op::LParen,
                ')' => Op::RParen,
                '[' => Op::LBracket,
                ']' => Op::RBracket,
                '{' => Op::LBrace,
                '}' => Op::RBrace,
                '|' => Op::Pipe,
                '&' => Op::Amp,
                '^' => Op::Caret,
                '~' => Op::Tilde,
                '!' => Op::Bang,
                ';' => Op::Semicolon,
                '@' => Op::At,
                other => {
                    let hint = match other {
                        '-' if rest.starts_with("--") => {
                            " ('--' is not an operator; use 'x = x - 1')"
                        }
                        '+' if rest.starts_with("++") => {
                            " ('++' is not an operator; use 'x = x + 1')"
                        }
                        '?' => " ('?' has no ternary form; use if/else, and '??' is not supported)",
                        _ => "",
                    };
                    self.diagnostics.push(Diagnostic::error(
                        "CTX001",
                        format!("unexpected character {other:?}{hint}"),
                        "رمز غير متوقع",
                        Span {
                            source: self.source_id,
                            start: start as u32,
                            end: (start + other.len_utf8()) as u32,
                        },
                    ));
                    return start + other.len_utf8();
                }
            };
            (op, ch.len_utf8())
        };
        self.tokens.push(Token::new(
            TokenKind::Op(op),
            Span {
                source: self.source_id,
                start: start as u32,
                end: (start + width) as u32,
            },
        ));
        match op {
            Op::LBrace => self.brace_depth += 1,
            Op::RBrace => self.brace_depth = self.brace_depth.saturating_sub(1),
            Op::LParen | Op::LBracket => self.paren_depth += 1,
            Op::RParen | Op::RBracket => {
                self.paren_depth = self.paren_depth.saturating_sub(1);
            }
            _ => {}
        }
        start + width
    }
}

fn measure_indent(line: &str) -> (usize, usize, bool) {
    let mut width = 0;
    let mut cursor = 0;
    let mut saw_space = false;
    let mut saw_tab = false;
    for ch in line.chars() {
        match ch {
            ' ' => {
                saw_space = true;
                width += 1;
                cursor += 1;
            }
            '\t' => {
                saw_tab = true;
                width += 4 - (width % 4);
                cursor += 1;
            }
            _ => break,
        }
    }
    (width, cursor, saw_space && saw_tab)
}

fn keyword(text: &str) -> Option<Keyword> {
    Some(match text {
        "show" => Keyword::Show,
        "if" => Keyword::If,
        "elif" => Keyword::Elif,
        "else" | "otherwise" => Keyword::Else,
        "then" => Keyword::Then,
        "repeat" => Keyword::Repeat,
        "while" => Keyword::While,
        "for" => Keyword::For,
        "in" => Keyword::In,
        "func" => Keyword::Func,
        "function" => Keyword::Function,
        "method" => Keyword::Method,
        "fn" => Keyword::Func,
        "return" => Keyword::Return,
        "ret" => Keyword::Return,
        "break" => Keyword::Break,
        "continue" => Keyword::Continue,
        "true" => Keyword::True,
        "false" => Keyword::False,
        "null" => Keyword::Null,
        "and" => Keyword::And,
        "or" => Keyword::Or,
        "not" => Keyword::Not,
        "use" => Keyword::Use,
        "input" => Keyword::Input,
        "class" => Keyword::Class,
        "inherit" => Keyword::Inherit,
        "async" => Keyword::Async,
        "await" => Keyword::Await,
        "try" => Keyword::Try,
        "catch" => Keyword::Catch,
        "finally" => Keyword::Finally,
        "throw" | "raise" => Keyword::Throw,
        "match" => Keyword::Match,
        "pass" => Keyword::Pass,
        "is" => Keyword::Is,
        "greater" => Keyword::Greater,
        "more" => Keyword::More,
        "less" => Keyword::Less,
        "than" => Keyword::Than,
        "at" => Keyword::At,
        "least" => Keyword::Least,
        "most" => Keyword::Most,
        "equal" => Keyword::Equal,
        "equals" => Keyword::Equals,
        "each" => Keyword::Each,
        "times" => Keyword::Times,
        "time" => Keyword::Times,
        "set" => Keyword::Set,
        "let" => Keyword::Let,
        "to" => Keyword::To,
        "from" => Keyword::From,
        "be" => Keyword::Be,
        "lambda" => Keyword::Lambda,
        "loop" => Keyword::Loop,
        _ => return None,
    })
}

pub fn parse_fstring_parts(raw: &str, base: u32) -> (Vec<FStrPart>, Option<u32>) {
    let mut parts = Vec::new();
    let mut literal = String::new();
    let mut unclosed = None;
    let mut chars = raw.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        match ch {
            '{' if chars.peek().map(|(_, next)| *next) == Some('{') => {
                chars.next();
                literal.push('{');
            }
            '}' if chars.peek().map(|(_, next)| *next) == Some('}') => {
                chars.next();
                literal.push('}');
            }
            '{' => {
                if !literal.is_empty() {
                    parts.push(FStrPart::Literal(decode_fstring_literal(&literal)));
                    literal.clear();
                }
                let expr_start = index + 1;
                let mut expr = String::new();
                let mut depth = 1;
                let mut quote = None;
                let mut closed = false;
                for (_, inner) in chars.by_ref() {
                    if let Some(active) = quote {
                        expr.push(inner);
                        if inner == active {
                            quote = None;
                        }
                        continue;
                    }
                    match inner {
                        '"' | '\'' => {
                            quote = Some(inner);
                            expr.push(inner);
                        }
                        '{' => {
                            depth += 1;
                            expr.push(inner);
                        }
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                closed = true;
                                break;
                            }
                            expr.push(inner);
                        }
                        _ => expr.push(inner),
                    }
                }
                if !closed {
                    unclosed = Some(base + index as u32);
                }
                parts.push(FStrPart::Expr(expr, base + expr_start as u32));
            }
            _ => literal.push(ch),
        }
    }
    if !literal.is_empty() {
        parts.push(FStrPart::Literal(decode_fstring_literal(&literal)));
    }
    (parts, unclosed)
}

fn decode_fstring_literal(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('0') => out.push('\0'),
            Some('a') => out.push('\u{07}'),
            Some('\\') => out.push('\\'),
            Some('"') => out.push('"'),
            Some('\'') => out.push('\''),
            Some('x') => {
                let digits: String = chars.by_ref().take(2).collect();
                if let Ok(value) = u8::from_str_radix(&digits, 16) {
                    out.push(value as char);
                }
            }
            Some('u') => {
                let mut digits = String::new();
                for next in chars.by_ref() {
                    if next == '{' {
                        continue;
                    }
                    if next == '}' {
                        break;
                    }
                    digits.push(next);
                }
                if let Ok(value) = u32::from_str_radix(&digits, 16)
                    && let Some(decoded) = char::from_u32(value)
                {
                    out.push(decoded);
                }
            }
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::lex;
    use crate::token::TokenKind;

    #[test]
    fn strips_bom_and_treats_unicode_separators_as_newlines() {
        let output = lex("\u{FEFF}set x to 1\u{2028}show str(x)\u{2029}", 0);
        assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
        assert!(
            output
                .tokens
                .iter()
                .any(|token| matches!(token.kind, TokenKind::Newline))
        );
    }

    fn string_value(source: &str) -> String {
        let output = lex(source, 0);
        assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
        output
            .tokens
            .into_iter()
            .find_map(|token| match token.kind {
                TokenKind::Str(value) => Some(value),
                _ => None,
            })
            .expect("string token")
    }

    #[test]
    fn decodes_unicode_hex_and_control_escapes() {
        assert_eq!(string_value(r#""\u0645""#), "\u{0645}");
        assert_eq!(string_value(r#""\u{1F600}""#), "\u{1F600}");
        assert_eq!(string_value(r#""\x41""#), "A");
        assert_eq!(string_value(r#""\0""#), "\0");
        assert_eq!(string_value(r#""\a""#), "\u{07}");
        assert_eq!(string_value(r#""\t\n\r""#), "\t\n\r");
        assert_eq!(
            string_value(r#""C:\\new\\table.txt""#),
            "C:\\new\\table.txt"
        );
    }

    #[test]
    fn unknown_and_invalid_escapes_are_errors() {
        for source in [r#""\q""#, r#""\u12""#, r#""\x""#, r#""\u{}""#] {
            let output = lex(source, 0);
            assert!(
                output
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code == "CTX001"),
                "{source} should be rejected"
            );
        }
        let unknown = lex(r#""\q""#, 0);
        assert!(
            unknown.diagnostics[0]
                .message_en
                .contains("unknown escape sequence '\\q'"),
            "{:?}",
            unknown.diagnostics
        );
    }

    #[test]
    fn foreign_syntax_errors_name_the_cortex_alternative() {
        for (source, needle) in [
            ("show 1 === 1", "use '=='"),
            ("show 1 /* note */", "use '#'"),
            ("set f to (x) -> x", "declare a named function"),
            ("show a ? 1 : 0", "no ternary"),
        ] {
            let output = lex(source, 0);
            let message = output
                .diagnostics
                .first()
                .map(|diagnostic| diagnostic.message_en.as_str())
                .unwrap_or("");
            assert!(
                message.contains(needle),
                "{source}: expected {needle:?} in {message:?}"
            );
        }
    }
}
