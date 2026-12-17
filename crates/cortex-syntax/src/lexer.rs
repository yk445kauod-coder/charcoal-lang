use crate::diagnostic::Diagnostic;
use crate::source::{SourceId, Span};
use crate::token::{Keyword, Op, Token, TokenKind};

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
            if self.brace_depth == 0 && self.paren_depth == 0 {
                self.apply_indent(width, line_start);
            }
            let mut cursor = line_start + content_start;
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
            }
            if self.paren_depth == 0 {
                self.tokens.push(Token::new(
                    TokenKind::Newline,
                    Span {
                        source: self.source_id,
                        start: raw_end as u32,
                        end: (raw_end + terminator_len) as u32,
                    },
                ));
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
            if width != *self.indents.last().unwrap() {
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
        if ch == '"' {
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
                cursor += 1;
                if cursor >= line_end {
                    break;
                }
                let escaped = self.source[cursor..].chars().next().unwrap();
                match escaped {
                    'n' => value.push('\n'),
                    't' => value.push('\t'),
                    'r' => value.push('\r'),
                    '\\' => value.push('\\'),
                    '"' => value.push('"'),
                    '\'' => value.push('\''),
                    other => value.push(other),
                }
                cursor += escaped.len_utf8();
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
                }
            }
        }
        let kind = if is_float {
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
        let (op, width) = if rest.starts_with("**=") {
            (Op::PowerAssign, 3)
        } else if rest.starts_with("//=") {
            (Op::FloorDivAssign, 3)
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
        } else if rest.starts_with("**") {
            (Op::Power, 2)
        } else if rest.starts_with("//") {
            (Op::FloorDiv, 2)
        } else if rest.starts_with("==") {
            (Op::EqEq, 2)
        } else if rest.starts_with("!=") {
            (Op::NotEq, 2)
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
                '!' => Op::Bang,
                ';' => Op::Semicolon,
                other => {
                    let hint = match other {
                        '-' if rest.starts_with("--") => {
                            " ('--' is not an operator; use 'x = x - 1')"
                        }
                        '+' if rest.starts_with("++") => {
                            " ('++' is not an operator; use 'x = x + 1')"
                        }
                        '^' => " ('^' is not exponentiation; use '**')",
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
        "loop" => Keyword::Loop,
        _ => return None,
    })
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
}
