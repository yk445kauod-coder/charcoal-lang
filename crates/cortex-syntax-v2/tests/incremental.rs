use cortex_syntax_v2::{SourceText, SyntaxDb, parse_tracked};
use salsa::Setter;

fn legacy(source: &str) -> cortex_syntax::ast::Program {
    let lexed = cortex_syntax::lex(source, 0);
    cortex_syntax::parse(lexed.tokens, 0).program
}

#[test]
fn tracked_parse_is_memoized_and_invalidated() {
    let mut db = SyntaxDb::default();
    let input = SourceText::new(&db, 0, "show 1\n".to_string());

    let first = parse_tracked(&db, input).clone();
    assert_eq!(first.ast, legacy("show 1\n"));
    assert!(std::ptr::eq(
        parse_tracked(&db, input),
        parse_tracked(&db, input)
    ));

    input.set_text(&mut db).to("show 2\n".to_string());
    let second = parse_tracked(&db, input);
    assert_ne!(&first, second);
    assert_eq!(second.ast, legacy("show 2\n"));
}

#[test]
fn tracked_parse_keeps_the_source_id() {
    let db = SyntaxDb::default();
    let input = SourceText::new(&db, 7, "show (\n".to_string());
    let parsed = parse_tracked(&db, input);
    assert!(!parsed.diagnostics.is_empty());
    assert!(
        parsed
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.span.source == 7)
    );
}
