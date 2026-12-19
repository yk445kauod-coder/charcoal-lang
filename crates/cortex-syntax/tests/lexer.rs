use cortex_syntax::lexer::lex;
use cortex_syntax::token::{Keyword, Op, TokenKind};

#[test]
fn lexes_show_and_arithmetic() {
    let out = lex("show 1 + 2\n", 0);
    let kinds: Vec<_> = out.tokens.iter().map(|t| t.kind.clone()).collect();
    assert_eq!(
        kinds,
        vec![
            TokenKind::Keyword(Keyword::Show),
            TokenKind::Int(1),
            TokenKind::Op(Op::Plus),
            TokenKind::Int(2),
            TokenKind::Newline,
            TokenKind::Eof,
        ]
    );
    assert!(out.diagnostics.is_empty());
}

#[test]
fn emits_indent_and_dedent() {
    let out = lex("if true:\n  show 1\nshow 2\n", 0);
    assert!(out.tokens.iter().any(|t| t.kind == TokenKind::Indent));
    assert!(out.tokens.iter().any(|t| t.kind == TokenKind::Dedent));
}

#[test]
fn keeps_arabic_strings() {
    let out = lex("show \"مرحبا يا يوسف\"\n", 0);
    assert!(
        out.tokens
            .iter()
            .any(|t| t.kind == TokenKind::Str("مرحبا يا يوسف".into()))
    );
}

#[test]
fn reports_unterminated_string() {
    let out = lex("show \"oops\n", 0);
    assert_eq!(out.diagnostics[0].code, "CTX001");
}

#[test]
fn mixed_tabs_and_spaces_report_chc001() {
    let out = lex("if true:\n\t show 1\n", 0);
    assert!(out.diagnostics.iter().any(|d| d.code == "CTX001"));
}

#[test]
fn braces_suppress_indent_tokens() {
    let out = lex("if true {\n  show 1\n}\n", 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert!(
        !out.tokens
            .iter()
            .any(|t| matches!(t.kind, TokenKind::Indent | TokenKind::Dedent))
    );
}

#[test]
fn braces_ignore_mixed_indentation() {
    let out = lex("if true {\n\t show 1\n  }\n", 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
}

#[test]
fn lexes_float_exponents() {
    let out = lex("1e3 1.5e-2 2E+4\n", 0);
    let floats: Vec<f64> = out
        .tokens
        .iter()
        .filter_map(|t| match t.kind {
            TokenKind::Float(value) => Some(value),
            _ => None,
        })
        .collect();
    assert_eq!(floats, vec![1000.0, 0.015, 20000.0]);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
}

#[test]
fn exponent_without_digits_is_an_invalid_number() {
    let out = lex("1e\n", 0);
    assert!(
        out.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "CTX001"
                && diagnostic.message_en.contains("invalid number")),
        "{:?}",
        out.diagnostics
    );
    assert!(
        !out.tokens
            .iter()
            .any(|token| matches!(&token.kind, TokenKind::Ident(name) if name == "e"))
    );
}

#[test]
fn lexes_radix_integer_literals() {
    let out = lex("0xFF 0b1010 0o17\n", 0);
    let ints: Vec<i64> = out
        .tokens
        .iter()
        .filter_map(|t| match t.kind {
            TokenKind::Int(value) => Some(value),
            _ => None,
        })
        .collect();
    assert_eq!(ints, vec![255, 10, 15]);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
}

#[test]
fn lexes_underscore_separators() {
    let out = lex("1_000_000 1_0.5_0 0x_FF\n", 0);
    let values: Vec<String> = out
        .tokens
        .iter()
        .filter_map(|t| match &t.kind {
            TokenKind::Int(value) => Some(value.to_string()),
            TokenKind::Float(value) => Some(value.to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(values, vec!["1000000", "10.5", "255"]);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
}

#[test]
fn rejects_malformed_radix_literals() {
    for source in ["0x\n", "0b102\n", "0o\n"] {
        let out = lex(source, 0);
        assert!(
            out.diagnostics.iter().any(|d| d.code == "CTX001"),
            "expected CTX001 for {source:?}"
        );
    }
}

#[test]
fn multiline_strings_and_trailing_operators_are_lexed() {
    let output = lex("set text to \"\"\"a\nb\"\"\"\nshow 1 +\n  2\n", 0);
    assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
    assert!(
        output
            .tokens
            .iter()
            .any(|token| matches!(&token.kind, TokenKind::Str(text) if text == "a\nb"))
    );
}

#[test]
fn fstring_escape_before_multibyte_char_does_not_panic() {
    let output = lex("show f\"\\é\"\n", 0);
    assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
    assert!(
        output
            .tokens
            .iter()
            .any(|token| matches!(token.kind, TokenKind::FStr(_)))
    );
}
