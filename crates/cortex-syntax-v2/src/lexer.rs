//! Logos-based tokenizer that preserves the legacy `cortex-syntax` token
//! stream. Indentation, newlines and diagnostics follow the same line-oriented
//! rules as the legacy lexer; logos handles the token shapes.

use cortex_syntax::diagnostic::Diagnostic;
use cortex_syntax::lexer::parse_fstring_parts;
use cortex_syntax::source::{SourceId, Span};
use cortex_syntax::token::{Keyword, Op, Token, TokenKind};
use logos::Logos;

#[derive(Logos, Debug, PartialEq)]
enum RawToken {
    #[regex(r"#[^\n]*", allow_greedy = true)]
    Comment,
    #[regex(r"[_\p{L}][_\p{L}\p{N}]*")]
    Ident,
    #[regex(
        r"0[xX][0-9A-Za-z_]*|0[bB][0-9A-Za-z_]*|0[oO][0-9A-Za-z_]*|[0-9][0-9_]*(\.[0-9][0-9_]*)?([eE][+-]?[0-9_]*)?"
    )]
    Number,
    #[regex(r#""([^"\\\n]|\\.)*""#)]
    Str,
    #[regex(r#"f"([^"\\\n]|\\.)*""#)]
    FStr,
    #[token("**=")]
    PowerAssign,
    #[token("//=")]
    FloorDivAssign,
    #[token("+=")]
    PlusAssign,
    #[token("-=")]
    MinusAssign,
    #[token("*=")]
    StarAssign,
    #[token("/=")]
    SlashAssign,
    #[token("%=")]
    PercentAssign,
    #[token("&=")]
    AmpAssign,
    #[token("|=")]
    PipeAssign,
    #[token("^=")]
    CaretAssign,
    #[token("<<=")]
    ShlAssign,
    #[token(">>=")]
    ShrAssign,
    #[token("**")]
    Power,
    #[token("//")]
    FloorDiv,
    #[token("==")]
    EqEq,
    #[token("!=")]
    NotEq,
    #[token("<=")]
    Le,
    #[token(">=")]
    Ge,
    #[token("&&")]
    AndAnd,
    #[token("||")]
    OrOr,
    #[token("+")]
    Plus,
    #[token("-")]
    Minus,
    #[token("*")]
    Star,
    #[token("/")]
    Slash,
    #[token("%")]
    Percent,
    #[token("<<")]
    Shl,
    #[token(">>")]
    Shr,
    #[token("<")]
    Lt,
    #[token(">")]
    Gt,
    #[token("=")]
    Assign,
    #[token(":")]
    Colon,
    #[token(",")]
    Comma,
    #[token(".")]
    Dot,
    #[token("(")]
    LParen,
    #[token(")")]
    RParen,
    #[token("[")]
    LBracket,
    #[token("]")]
    RBracket,
    #[token("{")]
    LBrace,
    #[token("}")]
    RBrace,
    #[token("|")]
    Pipe,
    #[token("&")]
    Amp,
    #[token("^")]
    Caret,
    #[token("~")]
    Tilde,
    #[token("@")]
    At,
    #[token("!")]
    Bang,
    #[token(";")]
    Semicolon,
    #[regex(r"[ \t]+", priority = 2)]
    Space,
    #[regex(r".", priority = 1)]
    Other,
}

pub struct LexOutput {
    pub tokens: Vec<Token>,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn lex(source: &str, source_id: SourceId) -> LexOutput {
    if source.contains("\"\"\"") {
        let legacy = cortex_syntax::lex(source, source_id);
        return LexOutput {
            tokens: legacy.tokens,
            diagnostics: legacy.diagnostics,
        };
    }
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
            self.tokenize_line(line_start + content_start, line_end);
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

    fn tokenize_line(&mut self, start: usize, line_end: usize) {
        let content = &self.source[start..line_end];
        let mut lexer = RawToken::lexer(content);
        while let Some(result) = lexer.next() {
            let span = lexer.span();
            let token_start = start + span.start;
            let token_end = start + span.end;
            let text = &content[span.start..span.end];
            match result {
                Ok(RawToken::Space) | Ok(RawToken::Comment) => {}
                Ok(RawToken::Other) => {
                    if text == "\"" {
                        self.diagnostics.push(Diagnostic::error(
                            "CTX001",
                            "unterminated string",
                            "نص غير مغلق",
                            Span {
                                source: self.source_id,
                                start: token_start as u32,
                                end: line_end as u32,
                            },
                        ));
                        return;
                    }
                    let character = text.chars().next().unwrap_or('?');
                    self.diagnostics.push(Diagnostic::error(
                        "CTX001",
                        format!("unexpected character {character:?}"),
                        "رمز غير متوقع",
                        Span {
                            source: self.source_id,
                            start: token_start as u32,
                            end: token_end as u32,
                        },
                    ));
                }
                Ok(raw) => self.push_raw(raw, text, token_start, token_end),
                Err(()) => {
                    let character = text.chars().next().unwrap_or('?');
                    self.diagnostics.push(Diagnostic::error(
                        "CTX001",
                        format!("unexpected character {character:?}"),
                        "رمز غير متوقع",
                        Span {
                            source: self.source_id,
                            start: token_start as u32,
                            end: token_end as u32,
                        },
                    ));
                }
            }
        }
    }

    fn push_raw(&mut self, raw: RawToken, text: &str, start: usize, end: usize) {
        let kind = match raw {
            RawToken::Ident => keyword(text)
                .map(TokenKind::Keyword)
                .unwrap_or_else(|| TokenKind::Ident(text.to_string())),
            RawToken::Number => self.number_kind(text, start, end),
            RawToken::Str => TokenKind::Str(decode_string(text)),
            RawToken::FStr => {
                let base = start as u32 + 2;
                let (parts, unclosed) = parse_fstring_parts(&text[2..text.len() - 1], base);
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
            RawToken::Comment | RawToken::Space | RawToken::Other => return,
            RawToken::Power => TokenKind::Op(Op::Power),
            RawToken::FloorDiv => TokenKind::Op(Op::FloorDiv),
            RawToken::PowerAssign => TokenKind::Op(Op::PowerAssign),
            RawToken::FloorDivAssign => TokenKind::Op(Op::FloorDivAssign),
            RawToken::PlusAssign => TokenKind::Op(Op::PlusAssign),
            RawToken::MinusAssign => TokenKind::Op(Op::MinusAssign),
            RawToken::StarAssign => TokenKind::Op(Op::StarAssign),
            RawToken::SlashAssign => TokenKind::Op(Op::SlashAssign),
            RawToken::PercentAssign => TokenKind::Op(Op::PercentAssign),
            RawToken::AmpAssign => TokenKind::Op(Op::AmpAssign),
            RawToken::PipeAssign => TokenKind::Op(Op::PipeAssign),
            RawToken::CaretAssign => TokenKind::Op(Op::CaretAssign),
            RawToken::ShlAssign => TokenKind::Op(Op::ShlAssign),
            RawToken::ShrAssign => TokenKind::Op(Op::ShrAssign),
            RawToken::EqEq => TokenKind::Op(Op::EqEq),
            RawToken::NotEq => TokenKind::Op(Op::NotEq),
            RawToken::Le => TokenKind::Op(Op::Le),
            RawToken::Ge => TokenKind::Op(Op::Ge),
            RawToken::AndAnd => TokenKind::Op(Op::AndAnd),
            RawToken::OrOr => TokenKind::Op(Op::OrOr),
            RawToken::Plus => TokenKind::Op(Op::Plus),
            RawToken::Minus => TokenKind::Op(Op::Minus),
            RawToken::Star => TokenKind::Op(Op::Star),
            RawToken::Slash => TokenKind::Op(Op::Slash),
            RawToken::Percent => TokenKind::Op(Op::Percent),
            RawToken::Shl => TokenKind::Op(Op::Shl),
            RawToken::Shr => TokenKind::Op(Op::Shr),
            RawToken::Lt => TokenKind::Op(Op::Lt),
            RawToken::Gt => TokenKind::Op(Op::Gt),
            RawToken::Assign => TokenKind::Op(Op::Assign),
            RawToken::Colon => TokenKind::Op(Op::Colon),
            RawToken::Comma => TokenKind::Op(Op::Comma),
            RawToken::Dot => TokenKind::Op(Op::Dot),
            RawToken::LParen => TokenKind::Op(Op::LParen),
            RawToken::RParen => TokenKind::Op(Op::RParen),
            RawToken::LBracket => TokenKind::Op(Op::LBracket),
            RawToken::RBracket => TokenKind::Op(Op::RBracket),
            RawToken::LBrace => TokenKind::Op(Op::LBrace),
            RawToken::RBrace => TokenKind::Op(Op::RBrace),
            RawToken::Pipe => TokenKind::Op(Op::Pipe),
            RawToken::Amp => TokenKind::Op(Op::Amp),
            RawToken::Caret => TokenKind::Op(Op::Caret),
            RawToken::Tilde => TokenKind::Op(Op::Tilde),
            RawToken::At => TokenKind::Op(Op::At),
            RawToken::Bang => TokenKind::Op(Op::Bang),
            RawToken::Semicolon => TokenKind::Op(Op::Semicolon),
        };
        match kind {
            TokenKind::Op(Op::LBrace) => self.brace_depth += 1,
            TokenKind::Op(Op::RBrace) => self.brace_depth = self.brace_depth.saturating_sub(1),
            TokenKind::Op(Op::LParen | Op::LBracket) => self.paren_depth += 1,
            TokenKind::Op(Op::RParen | Op::RBracket) => {
                self.paren_depth = self.paren_depth.saturating_sub(1)
            }
            _ => {}
        }
        self.tokens.push(Token::new(
            kind,
            Span {
                source: self.source_id,
                start: start as u32,
                end: end as u32,
            },
        ));
    }

    fn number_kind(&mut self, text: &str, start: usize, end: usize) -> TokenKind {
        let bytes = text.as_bytes();
        if bytes.len() >= 2 && bytes[0] == b'0' {
            let radix = match bytes[1] {
                b'x' | b'X' => Some(16u32),
                b'b' | b'B' => Some(2u32),
                b'o' | b'O' => Some(8u32),
                _ => None,
            };
            if let Some(radix) = radix {
                let digits: String = text[2..].chars().filter(|ch| *ch != '_').collect();
                if digits.is_empty() || !digits.chars().all(|ch| ch.is_digit(radix)) {
                    self.bad_number(start, end);
                    return TokenKind::Int(0);
                }
                return match i64::from_str_radix(&digits, radix) {
                    Ok(value) => TokenKind::Int(value),
                    Err(_) => {
                        self.bad_number(start, end);
                        TokenKind::Int(0)
                    }
                };
            }
        }
        let cleaned: String = text.chars().filter(|ch| *ch != '_').collect();
        if cleaned.contains(['.', 'e', 'E']) {
            match cleaned.parse::<f64>() {
                Ok(value) => TokenKind::Float(value),
                Err(_) => {
                    self.bad_number(start, end);
                    TokenKind::Int(0)
                }
            }
        } else {
            match cleaned.parse::<i64>() {
                Ok(value) => TokenKind::Int(value),
                Err(_) if cleaned == "9223372036854775808" => TokenKind::MinMagnitude,
                Err(_) => {
                    self.bad_number(start, end);
                    TokenKind::Int(0)
                }
            }
        }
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
}

fn decode_string(text: &str) -> String {
    let inner = &text[1..text.len().saturating_sub(1)];
    let chars: Vec<char> = inner.chars().collect();
    let mut value = String::new();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch != '\\' {
            value.push(ch);
            index += 1;
            continue;
        }
        index += 1;
        let Some(escaped) = chars.get(index).copied() else {
            value.push('\\');
            break;
        };
        match escaped {
            'n' => value.push('\n'),
            't' => value.push('\t'),
            'r' => value.push('\r'),
            '0' => value.push('\0'),
            'a' => value.push('\u{07}'),
            '\\' => value.push('\\'),
            '"' => value.push('"'),
            '\'' => value.push('\''),
            'x' => {
                if let Some(ch) = hex_chars(&chars, index + 1, 2) {
                    value.push(ch);
                    index += 2;
                } else {
                    value.push('x');
                }
            }
            'u' => {
                if chars.get(index + 1) == Some(&'{') {
                    let close = chars[index + 2..].iter().position(|ch| *ch == '}');
                    if let Some(close) = close {
                        if let Some(ch) = hex_chars(&chars, index + 2, close) {
                            value.push(ch);
                            index += close + 2;
                        } else {
                            value.push('u');
                        }
                    } else {
                        value.push('u');
                    }
                } else if let Some(ch) = hex_chars(&chars, index + 1, 4) {
                    value.push(ch);
                    index += 4;
                } else {
                    value.push('u');
                }
            }
            other => value.push(other),
        }
        index += 1;
    }
    value
}

fn hex_chars(chars: &[char], start: usize, count: usize) -> Option<char> {
    let digits: Option<Vec<u32>> = chars
        .get(start..start + count)?
        .iter()
        .map(|ch| ch.to_digit(16))
        .collect();
    char::from_u32(
        digits?
            .into_iter()
            .fold(0, |value, digit| value * 16 + digit),
    )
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

#[cfg(test)]
mod tests {
    use super::decode_string;

    #[test]
    fn decodes_escapes_like_the_legacy_lexer() {
        assert_eq!(decode_string(r#""\u001b[0m""#), "\u{1b}[0m");
        assert_eq!(decode_string(r#""\u{1F600}""#), "\u{1F600}");
        assert_eq!(decode_string(r#""\x41\a\0""#), "A\u{07}\0");
    }
}
