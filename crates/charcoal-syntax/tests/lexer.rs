use charcoal_syntax::lexer::lex;
use charcoal_syntax::token::{Keyword, Op, TokenKind};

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
    assert_eq!(out.diagnostics[0].code, "CHC001");
}

#[test]
fn mixed_tabs_and_spaces_report_chc001() {
    let out = lex("if true:\n\t show 1\n", 0);
    assert!(out.diagnostics.iter().any(|d| d.code == "CHC001"));
}

#[test]
fn accepts_arabic_keywords_and_aliases() {
    let src =
        "فئة شخص:\n  دالة أنشئ اسم:\n    أنا.اسم = اسم\n  دالة رحب:\n    أظهر \"أهلاً \" + أنا.اسم\n";
    let out = lex(src, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert!(
        out.tokens
            .iter()
            .any(|t| t.kind == TokenKind::Keyword(Keyword::Class))
    );
    assert!(
        out.tokens
            .iter()
            .any(|t| t.kind == TokenKind::Keyword(Keyword::Func))
    );
    assert!(
        out.tokens
            .iter()
            .any(|t| t.kind == TokenKind::Keyword(Keyword::Show))
    );
    assert!(
        out.tokens
            .iter()
            .any(|t| t.kind == TokenKind::Ident("init".into()))
    );
    assert!(
        out.tokens
            .iter()
            .any(|t| t.kind == TokenKind::Ident("me".into()))
    );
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
