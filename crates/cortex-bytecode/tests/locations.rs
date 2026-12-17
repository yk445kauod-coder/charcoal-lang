use cortex_bytecode::{compile_with_source, module::unpack_location};
use cortex_syntax::lexer::lex;
use cortex_syntax::parser::parse;

#[test]
fn call_sites_carry_columns() {
    let source = "show int(\"abc\")\n";
    let parsed = parse(lex(source, 0).tokens, 0);
    assert!(parsed.diagnostics.is_empty());
    let module = compile_with_source(&parsed.program, "main", source).unwrap();
    let function = &module.functions[module.main];
    let locations: Vec<(u32, u32)> = function
        .lines
        .iter()
        .copied()
        .map(unpack_location)
        .collect();
    assert!(
        locations
            .iter()
            .any(|(line, column)| *line == 1 && *column == 6),
        "call location missing: {locations:?}"
    );
}
