use cortex_syntax::ast::{Expr, MatchPattern, Stmt};
use cortex_syntax::lexer::lex;
use cortex_syntax::parser::parse;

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
fn parses_an_indented_block_inside_a_brace_block() {
    let src = "if true {\n  if true:\n    show 1\n}\nfor i in [1] {\n  if i == 1:\n    show i\n}\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert_eq!(out.program.statements.len(), 2);
    let Stmt::If { branches, .. } = &out.program.statements[0] else {
        panic!("expected outer if");
    };
    let Stmt::If {
        branches: inner, ..
    } = &branches[0].1.statements[0]
    else {
        panic!("expected inner if");
    };
    assert_eq!(inner[0].1.statements.len(), 1);
}

#[test]
fn parses_single_line_brace_block() {
    let out = parse(lex("if true { show 1 }\n", 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert!(matches!(out.program.statements[0], Stmt::If { .. }));
}

#[test]
fn parses_natural_language_loops_and_assignments() {
    let src = "set count to 0\nlet name be \"x\"\nrepeat 3 times { count = count + 1 }\nfor each item in [1, 2] { show item }\nloop { break }\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert_eq!(out.program.statements.len(), 5);
    assert!(matches!(out.program.statements[0], Stmt::Assign { .. }));
    assert!(matches!(out.program.statements[1], Stmt::Assign { .. }));
    assert!(matches!(out.program.statements[2], Stmt::Repeat { .. }));
    assert!(matches!(out.program.statements[3], Stmt::For { .. }));
    assert!(matches!(out.program.statements[4], Stmt::While { .. }));
}

#[test]
fn parses_natural_for_from_to() {
    let out = parse(
        lex(
            "for i from 1 to 3 { show i }
",
            0,
        )
        .tokens,
        0,
    );
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let Stmt::For { iterable, .. } = &out.program.statements[0] else {
        panic!("expected for");
    };
    assert!(matches!(iterable, cortex_syntax::ast::Expr::Call { .. }));
}

#[test]
fn parses_natural_comparisons() {
    use cortex_syntax::ast::{BinaryOp, Expr};
    let src = "if x is greater than 1 { show 1 }\nif x is at least 1 { show 2 }\nif x is not 5 { show 3 }\nif x equals 1 { show 4 }\nif x is less than or equal to 9 { show 5 }\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let expected = [
        BinaryOp::Gt,
        BinaryOp::Ge,
        BinaryOp::Ne,
        BinaryOp::Eq,
        BinaryOp::Le,
    ];
    for (stmt, op) in out.program.statements.iter().zip(expected) {
        let Stmt::If { branches, .. } = stmt else {
            panic!("expected if");
        };
        assert!(
            matches!(&branches[0].0, Expr::Binary { op: found, .. } if *found == op),
            "expected {op:?}, got {:?}",
            branches[0].0
        );
    }
}

#[test]
fn parses_forgiving_punctuation() {
    let src = "if true\n  show \"a\"\nelse if false\n  show \"b\"\nelse\n  show \"c\"\na = 1; b = 2; show a + b\nshow [1, 2,]\nshow {\"a\": 1,}\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert_eq!(out.program.statements.len(), 6);
}

#[test]
fn recovers_after_missing_expression() {
    let out = parse(lex("show 1\nx = )\nshow 2\n", 0).tokens, 0);
    assert!(!out.diagnostics.is_empty());
    assert_eq!(
        out.program
            .statements
            .iter()
            .filter(|stmt| matches!(stmt, Stmt::Show { .. }))
            .count(),
        2
    );
}

#[test]
fn reports_a_missing_closing_brace() {
    let out = parse(lex("if true {\n  show 1\n", 0).tokens, 0);
    assert!(
        out.diagnostics
            .iter()
            .any(|d| d.message_en == "expected '}'")
    );
}

#[test]
fn reports_an_invalid_set_target() {
    let out = parse(lex("set 1 to 2\n", 0).tokens, 0);
    assert!(
        out.diagnostics
            .iter()
            .any(|d| d.message_en == "invalid assignment target")
    );
}

#[test]
fn parses_match_with_brace_and_indented_arms() {
    let brace = "match value {\n  1: show \"one\"\n  2: show \"two\"\n  else: show \"many\"\n}\n";
    let out = parse(lex(brace, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let Stmt::Match {
        arms, else_body, ..
    } = &out.program.statements[0]
    else {
        panic!("expected match");
    };
    assert_eq!(arms.len(), 2);
    assert!(else_body.is_some());

    let indented = "match value:\n  1:\n    show \"one\"\n  else:\n    show \"many\"\n";
    let out = parse(lex(indented, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let Stmt::Match {
        arms, else_body, ..
    } = &out.program.statements[0]
    else {
        panic!("expected match");
    };
    assert_eq!(arms.len(), 1);
    assert!(else_body.is_some());
}

#[test]
fn parses_negative_and_literal_match_patterns() {
    let src = "match x {\n  -1: show \"neg\"\n  true: show \"yes\"\n  null: show \"none\"\n  \"s\": show \"str\"\n}\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let Stmt::Match { arms, .. } = &out.program.statements[0] else {
        panic!("expected match");
    };
    assert_eq!(arms.len(), 4);
}

#[test]
fn parses_list_and_dict_match_patterns() {
    let src = "match x {\n  [1, 2]: show \"list\"\n  {\"a\": 1}: show \"dict\"\n  else: show \"other\"\n}\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let Stmt::Match { arms, .. } = &out.program.statements[0] else {
        panic!("expected match");
    };
    assert_eq!(arms.len(), 2);
    assert!(matches!(&arms[0].0, MatchPattern::Value(expr) if matches!(**expr, Expr::List(_))));
    assert!(matches!(&arms[1].0, MatchPattern::Value(expr) if matches!(**expr, Expr::Dict(_))));
}

#[test]
fn stray_brace_in_match_arm_does_not_loop() {
    // Fuzzer regression: `synchronize()` stalls on `}` inside an indented
    // match arm, which used to spin forever and exhaust memory.
    let src = "\u{1}/\n\nmatch\n\n\n\n\n\n\n//\n////}";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(!out.diagnostics.is_empty());
}
