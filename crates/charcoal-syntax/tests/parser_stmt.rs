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

#[test]
fn parses_brace_blocks_for_every_statement() {
    let src = "if x {\n  show 1\n} else {\n  show 2\n}\nfunc add a b {\n  return a + b\n}\nclass A {\n  func f {\n    return 1\n  }\n}\nwhile false {\n  break\n}\nfor i in [1] {\n  show i\n}\nrepeat 2 {\n  show \"x\"\n}\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert_eq!(out.program.statements.len(), 6);
    assert!(matches!(out.program.statements[0], Stmt::If { .. }));
    assert!(matches!(out.program.statements[1], Stmt::Func { .. }));
    assert!(matches!(out.program.statements[2], Stmt::Class { .. }));
    assert!(matches!(out.program.statements[3], Stmt::While { .. }));
    assert!(matches!(out.program.statements[4], Stmt::For { .. }));
    assert!(matches!(out.program.statements[5], Stmt::Repeat { .. }));
}

#[test]
fn parses_braces_inside_an_indented_block() {
    let src = "if x:\n  if y {\n    show 1\n  }\n  else {\n    show 2\n  }\n  show 3\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let Stmt::If { branches, .. } = &out.program.statements[0] else {
        panic!("expected outer if");
    };
    assert_eq!(branches[0].1.statements.len(), 2);
    let Stmt::If { else_body, .. } = &branches[0].1.statements[0] else {
        panic!("expected inner if");
    };
    assert!(else_body.is_some());
}

#[test]
fn parses_single_line_brace_block() {
    let out = parse(lex("if true { show 1 }\n", 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert!(matches!(out.program.statements[0], Stmt::If { .. }));
}
