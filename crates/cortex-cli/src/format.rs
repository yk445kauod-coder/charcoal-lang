//! Conservative source formatting and style checks.
//!
//! The default formatter only changes whitespace that cannot alter program
//! meaning: CRLF line endings, trailing whitespace and the final newline.
//! `--indent[=N]` additionally re-indents brace-delimited blocks; strings,
//! escapes and comments are preserved.

pub use cortex_syntax::format_source;
pub use cortex_syntax::lint::{LintIssue, line_column, lint_source};

#[cfg(test)]
mod tests {
    use super::{format_source, lint_source};
    use cortex_syntax::lexer::lex;
    use cortex_syntax::parser::parse;

    fn token_kinds(text: &str) -> Vec<cortex_syntax::token::TokenKind> {
        let lexed = lex(text, 0);
        let mut kinds: Vec<_> = lexed
            .tokens
            .into_iter()
            .map(|token| token.kind)
            .filter(|kind| !matches!(kind, cortex_syntax::token::TokenKind::Eof))
            .collect();
        while matches!(kinds.last(), Some(cortex_syntax::token::TokenKind::Newline)) {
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
    fn formatter_collapses_spacing_between_tokens() {
        assert_eq!(
            format_source("set   x   to   1\nshow   str(x)\n"),
            "set x to 1\nshow str(x)\n"
        );
        assert_eq!(
            format_source("show \"a   b\"   #   note\n"),
            "show \"a   b\" #   note\n"
        );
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
        assert!(issues.iter().any(|issue| issue.code == "CTX901"));
        assert!(issues.iter().any(|issue| issue.code == "CTX902"));
    }

    #[test]
    fn linter_accepts_clean_source() {
        assert!(lint_source("show 1\n").is_empty());
    }
}
