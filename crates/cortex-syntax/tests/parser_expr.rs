use cortex_syntax::ast::{BinaryOp, Expr, Stmt};
use cortex_syntax::lexer::lex;
use cortex_syntax::parser::parse;

#[test]
fn multiplication_binds_tighter_than_addition() {
    let out = parse(lex("show 1 + 2 * 3\n", 0).tokens, 0);
    assert!(out.diagnostics.is_empty());
    let Stmt::Show { value, .. } = &out.program.statements[0] else {
        panic!()
    };
    let Expr::Binary {
        op: BinaryOp::Add,
        right,
        ..
    } = value
    else {
        panic!()
    };
    assert!(matches!(
        **right,
        Expr::Binary {
            op: BinaryOp::Mul,
            ..
        }
    ));
}

#[test]
fn parses_calls_indexes_and_members() {
    let out = parse(lex("show a.b[0](1, 2)\n", 0).tokens, 0);
    assert!(out.diagnostics.is_empty());
    assert!(matches!(&out.program.statements[0], Stmt::Show { .. }));
}

#[test]
fn parses_await_expression() {
    let out = parse(lex("show await add(1, 2)\n", 0).tokens, 0);
    assert!(out.diagnostics.is_empty());
    let Stmt::Show { value, .. } = &out.program.statements[0] else {
        panic!()
    };
    assert!(matches!(value, Expr::Await { .. }));
}

#[test]
fn parses_list_and_dict_literals() {
    let out = parse(lex("show [1, 2, {\"a\": 3}]\n", 0).tokens, 0);
    assert!(out.diagnostics.is_empty());
}

#[test]
fn parses_multiline_lists_and_dicts() {
    let out = parse(
        lex("x = [\n  1,\n  2\n]\nd = {\n  \"a\": 1\n}\n", 0).tokens,
        0,
    );
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
}

#[test]
fn parses_multiline_calls_and_parentheses() {
    let out = parse(
        lex("show add(\n  1,\n  2\n)\nshow (\n  1 +\n  2\n)\n", 0).tokens,
        0,
    );
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
}

#[test]
fn long_flat_chains_are_rejected_without_overflow() {
    let source = format!("show {}\n", "1+".repeat(60_000) + "1");
    let lexed = cortex_syntax::lex(&source, 0);
    let parsed = cortex_syntax::parse(lexed.tokens, 0);
    assert!(
        parsed
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message_en.contains("chain is too long")),
        "expected a chain-length diagnostic, got {:?}",
        parsed.diagnostics
    );
}

#[test]
fn moderate_flat_chains_still_parse() {
    let source = format!("show {}\n", "1+".repeat(1_000) + "1");
    let lexed = cortex_syntax::lex(&source, 0);
    let parsed = cortex_syntax::parse(lexed.tokens, 0);
    assert!(
        parsed.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        parsed.diagnostics
    );
}

#[test]
fn fstring_unclosed_interpolation_points_at_the_brace() {
    let source = "show f\"{name\"\n";
    let lexed = cortex_syntax::lex(source, 0);
    let diagnostic = lexed
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.message_en.contains("unterminated interpolation"))
        .expect("expected an unterminated interpolation diagnostic");
    assert_eq!(diagnostic.code, "CTX002");
    assert_eq!(
        diagnostic.span.start as usize,
        source.find('{').expect("opening brace")
    );
}

#[test]
fn fstring_expression_errors_point_inside_the_string() {
    let source = "show f\"{}\"\n";
    let lexed = cortex_syntax::lex(source, 0);
    let parsed = cortex_syntax::parse(lexed.tokens, 0);
    let diagnostic = parsed
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "CTX002")
        .expect("expected a parse diagnostic");
    assert_eq!(
        diagnostic.span.start as usize,
        source.find('{').expect("opening brace") + 1
    );
}

#[test]
fn minimum_i64_literal_parses_under_unary_minus() {
    let parsed = cortex_syntax::parse(
        cortex_syntax::lex("show -9223372036854775808\n", 0).tokens,
        0,
    );
    assert!(
        parsed.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        parsed.diagnostics
    );
    match &parsed.program.statements[0] {
        cortex_syntax::Stmt::Show { value, .. } => {
            assert_eq!(value, &cortex_syntax::Expr::Int(i64::MIN));
        }
        other => panic!("expected show, got {other:?}"),
    }
}

#[test]
fn out_of_range_integer_literal_is_an_error() {
    let parsed = cortex_syntax::parse(
        cortex_syntax::lex("show 9223372036854775808\n", 0).tokens,
        0,
    );
    assert!(
        parsed
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "CTX001"
                && diagnostic.message_en.contains("out of range")),
        "expected an out-of-range diagnostic, got {:?}",
        parsed.diagnostics
    );
}

#[test]
fn malformed_exponent_is_an_invalid_number() {
    let lexed = cortex_syntax::lex("show 1e\n", 0);
    assert!(
        lexed
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "CTX001"
                && diagnostic.message_en.contains("invalid number")),
        "expected an invalid-number diagnostic, got {:?}",
        lexed.diagnostics
    );
    assert!(
        !lexed.tokens.iter().any(
            |token| matches!(&token.kind, cortex_syntax::token::TokenKind::Ident(name) if name == "e")
        ),
        "the exponent marker must not become an identifier"
    );
}

#[test]
fn parses_keyword_arguments() {
    let out = parse(lex("show f(1, width=3, height=4)\n", 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let Stmt::Show { value, .. } = &out.program.statements[0] else {
        panic!()
    };
    let Expr::Call { args, .. } = value else {
        panic!()
    };
    assert_eq!(args.len(), 3);
    assert!(matches!(&args[0], Expr::Int(1)));
    assert!(matches!(&args[1], Expr::Kwarg { name, .. } if name == "width"));
    assert!(matches!(&args[2], Expr::Kwarg { name, .. } if name == "height"));
}
