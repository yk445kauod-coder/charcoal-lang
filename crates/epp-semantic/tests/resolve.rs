use epp_semantic::resolve;
use epp_syntax::lexer::lex;
use epp_syntax::parser::parse;

fn parse_src(src: &str) -> epp_syntax::ast::Program {
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    out.program
}

#[test]
fn duplicate_function_is_epp201() {
    let out = resolve(&parse_src("func f:\n  show 1\nfunc f:\n  show 2\n"));
    assert!(out.diagnostics.iter().any(|d| d.code == "EPP201"));
}

#[test]
fn break_outside_loop_is_epp202() {
    let out = resolve(&parse_src("break\n"));
    assert!(out.diagnostics.iter().any(|d| d.code == "EPP202"));
}

#[test]
fn nested_function_is_epp204() {
    let src = "func outer:\n  func inner:\n    show 1\n";
    let out = resolve(&parse_src(src));
    assert!(out.diagnostics.iter().any(|d| d.code == "EPP204"));
}
