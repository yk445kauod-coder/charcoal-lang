use charcoal_semantic::resolve;
use charcoal_syntax::lexer::lex;
use charcoal_syntax::parser::parse;

fn parse_src(src: &str) -> charcoal_syntax::ast::Program {
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    out.program
}

#[test]
fn duplicate_function_is_charcoal201() {
    let out = resolve(&parse_src("func f:\n  show 1\nfunc f:\n  show 2\n"));
    assert!(out.diagnostics.iter().any(|d| d.code == "CHC201"));
}

#[test]
fn break_outside_loop_is_charcoal202() {
    let out = resolve(&parse_src("break\n"));
    assert!(out.diagnostics.iter().any(|d| d.code == "CHC202"));
}

#[test]
fn rejects_duplicate_class_methods() {
    let out = resolve(&parse_src(
        "class A:\n  func f:\n    return 1\n  func f:\n    return 2\n",
    ));
    assert!(out.diagnostics.iter().any(|d| d.code == "CHC201"));
}

#[test]
fn rejects_non_function_class_members() {
    let out = resolve(&parse_src("class A:\n  show 1\n"));
    assert!(out.diagnostics.iter().any(|d| d.code == "CHC204"));
}

#[test]
fn rejects_me_as_method_parameter() {
    let out = resolve(&parse_src("class A:\n  func f me:\n    return me\n"));
    assert!(out.diagnostics.iter().any(|d| d.code == "CHC201"));
}

#[test]
fn undefined_name_is_charcoal003() {
    let known = std::collections::HashSet::new();
    let out = charcoal_semantic::resolve_with_known(&parse_src("show missing\n"), &known);
    assert!(out.diagnostics.iter().any(|d| d.code == "CHC003"));
}

#[test]
fn known_native_is_not_flagged_as_undefined() {
    let known: std::collections::HashSet<String> = ["len".to_string()].into_iter().collect();
    let out = charcoal_semantic::resolve_with_known(&parse_src("show len([1, 2])\n"), &known);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
}

#[test]
fn forward_reference_to_function_is_not_undefined() {
    let known = std::collections::HashSet::new();
    let out = charcoal_semantic::resolve_with_known(
        &parse_src("show helper(2)\nfunc helper x:\n  return x\n"),
        &known,
    );
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
}

#[test]
fn nested_function_is_allowed() {
    let out = resolve(&parse_src(
        "func outer:\n  func inner:\n    return 1\n  return inner\n",
    ));
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
}

#[test]
fn doubly_nested_function_is_allowed() {
    let out = resolve(&parse_src(
        "func a:\n  func b:\n    func c:\n      return 1\n    return c\n  return b\n",
    ));
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
}
