use charcoal_bytecode::{Op, compile, verify};
use charcoal_syntax::lexer::lex;
use charcoal_syntax::parser::parse;

#[test]
fn compiles_if_and_loops_with_patches() {
    let src = "if x:\n  show 1\nelse:\n  show 2\nwhile x:\n  break\nfor i in [1,2]:\n  show i\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let module = compile(&out.program, "t").unwrap();
    let code = &module.functions[module.main].code;
    assert!(code.iter().any(|op| matches!(op, Op::JumpIfFalse(_))));
    assert!(code.iter().any(|op| matches!(op, Op::Jump(_))));
}

#[test]
fn compiles_function_and_call() {
    let src = "func add a b:\n  return a + b\nshow add 2 3\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let module = compile(&out.program, "t").unwrap();
    assert!(
        module
            .functions
            .iter()
            .any(|p| p.name == "add" && p.arity == 2)
    );
    assert!(
        module.functions[module.main]
            .code
            .iter()
            .any(|op| matches!(op, Op::Call(2)))
    );
}

#[test]
fn compiles_async_functions_and_await() {
    let src = "async func add a b:\n  return a + b\nf = add(1, 2)\nshow await f\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let module = compile(&out.program, "t").unwrap();
    assert!(verify(&module).is_ok());
    let main = &module.functions[module.main].code;
    assert!(main.iter().any(|op| matches!(op, Op::MakeAsyncFunction(_))));
    assert!(main.contains(&Op::Await));
    let bytes = charcoal_bytecode::serialize(&module);
    let back = charcoal_bytecode::deserialize(&bytes).unwrap();
    assert!(verify(&back).is_ok());
    assert!(back.functions[back.main].code.contains(&Op::Await));
}

#[test]
fn verifier_accepts_compiled_programs() {
    let out = parse(lex("x = 1\nshow x + 2\n", 0).tokens, 0);
    let module = compile(&out.program, "t").unwrap();
    assert!(verify(&module).is_ok());
}

#[test]
fn compiles_class_methods_and_me() {
    let src = "class A:\n  func f x:\n    return me.x + x\nshow A()\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let module = compile(&out.program, "t").unwrap();
    let method = module
        .functions
        .iter()
        .find(|p| p.name == "f")
        .expect("method proto");
    assert_eq!(method.arity, 1);
    assert!(method.locals >= 2);
    assert!(method.code.contains(&Op::GetLocal(0)));
    assert!(
        module.functions[module.main]
            .code
            .iter()
            .any(|op| matches!(op, Op::MakeClass(_, 1)))
    );
}

#[test]
fn compile_rejects_duplicate_functions_without_the_resolver() {
    let out = parse(
        lex("func f:\n  return 1\nfunc f:\n  return 2\n", 0).tokens,
        0,
    );
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let errs = compile(&out.program, "t").unwrap_err();
    assert_eq!(errs[0].code, "CHC204");
}

#[test]
fn compile_rejects_duplicate_methods_without_the_resolver() {
    let out = parse(
        lex(
            "class A:\n  func f:\n    return 1\n  func f:\n    return 2\n",
            0,
        )
        .tokens,
        0,
    );
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let errs = compile(&out.program, "t").unwrap_err();
    assert_eq!(errs[0].code, "CHC204");
}

#[test]
fn compiles_match_to_comparisons_and_jumps() {
    let src = "match x {\n  1: show \"one\"\n  else: show \"many\"\n}\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let module = compile(&out.program, "t").unwrap();
    let code = &module.functions[module.main].code;
    assert!(code.iter().any(|op| matches!(op, Op::SetLocal(_))));
    assert!(code.contains(&Op::Eq));
    assert!(code.iter().any(|op| matches!(op, Op::JumpIfFalse(_))));
}
