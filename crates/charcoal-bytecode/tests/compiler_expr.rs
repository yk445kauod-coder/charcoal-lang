use charcoal_bytecode::{Op, compile};
use charcoal_syntax::lexer::lex;
use charcoal_syntax::parser::parse;

#[test]
fn compiles_precedence_to_postfix_order() {
    let out = parse(lex("show 1 + 2 * 3\n", 0).tokens, 0);
    let module = compile(&out.program, "t").unwrap();
    let code = &module.functions[module.main].code;
    assert!(matches!(code[0], Op::Const(_)));
    assert!(matches!(code[1], Op::Const(_)));
    let mul = code.iter().position(|op| matches!(op, Op::Mul)).unwrap();
    let add = code.iter().position(|op| matches!(op, Op::Add)).unwrap();
    let show = code.iter().position(|op| matches!(op, Op::Show)).unwrap();
    assert!(mul < add && add < show);
}

#[test]
fn compiles_globals_and_locals() {
    let out = parse(
        lex("x = 1\nfunc f a:\n  b = a + x\n  return b\n", 0).tokens,
        0,
    );
    let module = compile(&out.program, "t").unwrap();
    assert!(module.globals.contains(&"x".to_string()));
    let f = module.functions.iter().find(|p| p.name == "f").unwrap();
    assert_eq!(f.arity, 1);
    assert!(f.locals >= 2);
}
