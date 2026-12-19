use cortex_semantic::resolve;
use cortex_syntax::lexer::lex;
use cortex_syntax::parser::parse;

fn parse_src(src: &str) -> cortex_syntax::ast::Program {
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    out.program
}

#[test]
fn duplicate_function_is_cortex201() {
    let out = resolve(&parse_src("func f:\n  show 1\nfunc f:\n  show 2\n"));
    assert!(out.diagnostics.iter().any(|d| d.code == "CTX201"));
}

#[test]
fn break_outside_loop_is_cortex202() {
    let out = resolve(&parse_src("break\n"));
    assert!(out.diagnostics.iter().any(|d| d.code == "CTX202"));
}

#[test]
fn rejects_duplicate_class_methods() {
    let out = resolve(&parse_src(
        "class A:\n  func f:\n    return 1\n  func f:\n    return 2\n",
    ));
    assert!(out.diagnostics.iter().any(|d| d.code == "CTX201"));
}

#[test]
fn rejects_non_function_class_members() {
    let out = resolve(&parse_src("class A:\n  show 1\n"));
    assert!(out.diagnostics.iter().any(|d| d.code == "CTX204"));
}

#[test]
fn rejects_me_as_method_parameter() {
    let out = resolve(&parse_src("class A:\n  func f me:\n    return me\n"));
    assert!(out.diagnostics.iter().any(|d| d.code == "CTX201"));
}

#[test]
fn undefined_name_is_cortex003() {
    let known = std::collections::HashSet::new();
    let out = cortex_semantic::resolve_with_known(&parse_src("show missing\n"), &known);
    assert!(out.diagnostics.iter().any(|d| d.code == "CTX003"));
}

#[test]
fn known_native_is_not_flagged_as_undefined() {
    let known: std::collections::HashSet<String> = ["len".to_string()].into_iter().collect();
    let out = cortex_semantic::resolve_with_known(&parse_src("show len([1, 2])\n"), &known);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
}

#[test]
fn forward_reference_to_function_is_not_undefined() {
    let known = std::collections::HashSet::new();
    let out = cortex_semantic::resolve_with_known(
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

#[test]
fn undefined_name_suggests_a_close_known_name() {
    let known = std::collections::HashSet::new();
    let out = cortex_semantic::resolve_with_known(&parse_src("count = 1\nshow cuont\n"), &known);
    assert!(
        out.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message_en.contains("did you mean 'count'?"))
    );
}

#[test]
fn one_character_undefined_name_gets_no_suggestion() {
    let known: std::collections::HashSet<String> = ["e".to_string()].into_iter().collect();
    let out = cortex_semantic::resolve_with_known(&parse_src("show x\n"), &known);
    let diagnostic = out
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "CTX003")
        .expect("undefined name");
    assert!(
        !diagnostic.message_en.contains("did you mean"),
        "unexpected suggestion: {}",
        diagnostic.message_en
    );
}
