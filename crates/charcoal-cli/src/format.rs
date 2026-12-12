//! Conservative source formatting and style checks.
//!
//! The formatter only changes whitespace that cannot alter program meaning:
//! CRLF line endings, trailing whitespace and the final newline. It never
//! re-indents or rewrites tokens.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintIssue {
    pub line: u32,
    pub column: u32,
    pub code: &'static str,
    pub message: String,
}

pub fn format_source(source: &str) -> String {
    let normalized = source.replace("\r\n", "\n");
    let mut output = String::with_capacity(normalized.len() + 1);
    for (index, line) in normalized.split('\n').enumerate() {
        if index > 0 {
            output.push('\n');
        }
        output.push_str(line.trim_end());
    }
    if !output.is_empty() && !output.ends_with('\n') {
        output.push('\n');
    }
    output
}

pub fn line_column(source: &str, offset: usize) -> (u32, u32) {
    let offset = offset.min(source.len());
    let line = source[..offset].matches('\n').count() as u32 + 1;
    let line_start = source[..offset]
        .rfind('\n')
        .map(|index| index + 1)
        .unwrap_or(0);
    let column = source[line_start..offset].chars().count() as u32 + 1;
    (line, column)
}

pub fn lint_source(source: &str) -> Vec<LintIssue> {
    let mut issues = Vec::new();
    if source.contains("\r\n") {
        issues.push(LintIssue {
            line: 1,
            column: 1,
            code: "CHC900",
            message: "CRLF line endings; run `charcoal fmt`".into(),
        });
    }
    if !source.is_empty() && !source.ends_with('\n') {
        let line = source.lines().count().max(1) as u32;
        let column = source
            .lines()
            .last()
            .map(|line| line.chars().count() + 1)
            .unwrap_or(1) as u32;
        issues.push(LintIssue {
            line,
            column,
            code: "CHC901",
            message: "file does not end with a newline".into(),
        });
    }
    for (index, line) in source.split('\n').enumerate() {
        let line_number = index as u32 + 1;
        if line.len() != line.trim_end().len() {
            let column = line.trim_end().chars().count() + 1;
            issues.push(LintIssue {
                line: line_number,
                column: column as u32,
                code: "CHC902",
                message: "trailing whitespace".into(),
            });
        }
        let width = line.chars().count();
        if width > 120 {
            issues.push(LintIssue {
                line: line_number,
                column: 121,
                code: "CHC903",
                message: format!("line is {width} characters; limit is 120"),
            });
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::{format_source, lint_source};
    use charcoal_syntax::lexer::lex;
    use charcoal_syntax::parser::parse;

    fn token_kinds(text: &str) -> Vec<charcoal_syntax::token::TokenKind> {
        let lexed = lex(text, 0);
        let mut kinds: Vec<_> = lexed
            .tokens
            .into_iter()
            .map(|token| token.kind)
            .filter(|kind| !matches!(kind, charcoal_syntax::token::TokenKind::Eof))
            .collect();
        while matches!(
            kinds.last(),
            Some(charcoal_syntax::token::TokenKind::Newline)
        ) {
            kinds.pop();
        }
        kinds
    }

    #[test]
    fn formatter_preserves_the_token_stream() {
        let sources = [
            "show 1\r\nset x to 2   \n",
            "func greet name {\n  return name\n}\nshow greet(\"Ali\")",
            "if true then\n  show \"ok\"\nelse\n  show \"no\"\n",
        ];
        for source in sources {
            let formatted = format_source(source);
            assert_eq!(token_kinds(source), token_kinds(&formatted), "{source:?}");
        }
    }

    fn without_spans(text: &str) -> String {
        let mut output = String::new();
        let mut rest = text;
        while let Some(index) = rest.find("span: Span {") {
            output.push_str(&rest[..index]);
            let after = &rest[index..];
            rest = after.find('}').map(|end| &after[end + 1..]).unwrap_or("");
        }
        output.push_str(rest);
        output
    }

    #[test]
    fn formatter_normalizes_line_endings_and_final_newline() {
        assert_eq!(format_source("show 1\r\nshow 2"), "show 1\nshow 2\n");
    }

    #[test]
    fn formatter_removes_trailing_whitespace_only() {
        assert_eq!(format_source("  show 1  \n\n"), "  show 1\n\n");
    }

    #[test]
    fn formatter_is_idempotent() {
        let source = "show 1  \r\n\nset x to 2\t\r\n";
        let once = format_source(source);
        assert_eq!(format_source(&once), once);
    }

    #[test]
    fn formatter_preserves_the_ast() {
        let samples = [
            "show 1  \r\n",
            "set x to 2\nif x > 1 {\n  show x  \n}\n",
            "func add a b {\n  return a + b\n}\nshow add(1, 2)",
            "# comment  \nshow \"text\"\n",
        ];
        for source in samples {
            let before = parse(lex(source, 0).tokens, 0);
            let formatted = format_source(source);
            let after = parse(lex(&formatted, 0).tokens, 0);
            assert_eq!(
                without_spans(&format!("{:?}", before.program)),
                without_spans(&format!("{:?}", after.program)),
                "source: {source:?}"
            );
        }
    }

    #[test]
    fn formatter_keeps_empty_source_empty() {
        assert_eq!(format_source(""), "");
    }

    #[test]
    fn linter_reports_missing_newline_and_trailing_space() {
        let issues = lint_source("show 1  ");
        assert!(issues.iter().any(|issue| issue.code == "CHC901"));
        assert!(issues.iter().any(|issue| issue.code == "CHC902"));
    }

    #[test]
    fn linter_accepts_clean_source() {
        assert!(lint_source("show 1\n").is_empty());
    }
}
