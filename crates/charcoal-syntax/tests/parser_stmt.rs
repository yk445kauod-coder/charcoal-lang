use charcoal_syntax::ast::Stmt;
use charcoal_syntax::lexer::lex;
use charcoal_syntax::parser::parse;

#[test]
fn parses_if_elif_else() {
    let src = "if x:\n  show 1\nelif y:\n  show 2\nelse:\n  show 3\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert!(matches!(out.program.statements[0], Stmt::If { .. }));
}

#[test]
fn parses_loops_and_functions() {
    let src = "for i in [1, 2]:\n  show i\nfunc add a b:\n  return a + b\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert!(matches!(out.program.statements[0], Stmt::For { .. }));
    assert!(matches!(out.program.statements[1], Stmt::Func { .. }));
}

#[test]
fn parses_class_with_inheritance_and_methods() {
    let src = "class Dog inherit Animal:\n  func speak:\n    show \"woof\"\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert!(matches!(
        &out.program.statements[0],
        Stmt::Class { name, base: Some(base), body, .. }
            if name == "Dog" && base == "Animal" && body.statements.len() == 1
    ));
}
