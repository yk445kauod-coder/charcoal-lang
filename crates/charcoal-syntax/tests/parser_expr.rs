use charcoal_syntax::ast::{BinaryOp, Expr, Stmt};
use charcoal_syntax::lexer::lex;
use charcoal_syntax::parser::parse;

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
