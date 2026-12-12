use charcoal_bytecode::{FunctionProto, Module, Op};
use charcoal_runtime::{compile_source, run_module, run_source};

#[test]
fn crlf_sources_lex_and_run() {
    let result = run_source("show 1\r\nshow 2\r\n", "crlf").unwrap();
    assert_eq!(result.output, "1\n2\n");
}

#[test]
fn hex_decode_multibyte_input_returns_an_error_instead_of_panicking() {
    let diagnostics = run_source("show hex_decode(\"é\")\n", "hex").unwrap_err();
    assert_eq!(diagnostics[0].code, "CHC302");
}

#[test]
fn functions_inside_top_level_blocks_are_rejected() {
    let diagnostics = compile_source(
        "if true:\n  func helper x:\n    return x\nshow helper(1)\n",
        "nested",
    )
    .unwrap_err();
    assert_eq!(diagnostics[0].code, "CHC204");
}

#[test]
fn classes_inside_top_level_blocks_are_rejected() {
    let diagnostics = compile_source(
        "if true:\n  class A:\n    func f:\n      return 1\n",
        "nested",
    )
    .unwrap_err();
    assert_eq!(diagnostics[0].code, "CHC204");
}

#[test]
fn malformed_module_is_rejected_before_vm_execution() {
    let module = Module {
        name: "bad".into(),
        globals: vec![],
        main: 0,
        functions: vec![FunctionProto {
            name: "main".into(),
            arity: 1,
            locals: 0,
            constants: vec![],
            code: vec![Op::Null, Op::Return],
            lines: vec![1, 1],
        }],
    };
    let diagnostics = run_module(module).unwrap_err();
    assert_eq!(diagnostics[0].code, "CHC204");
}

#[test]
fn exception_payload_survives_garbage_collection() {
    let result = run_source(
        "i = 0\ntotal = 0\nwhile i < 5000:\n  try:\n    x = 1 / 0\n  catch e:\n    total = total + len(e)\n  i = i + 1\nshow total\n",
        "gc-exception",
    )
    .unwrap();
    assert!(!result.output.trim().is_empty());
}
