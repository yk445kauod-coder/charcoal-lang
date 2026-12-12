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

#[test]
fn for_iterates_dict_keys_lists_and_strings() {
    let result = run_source(
        "d = {\"a\": 1, \"b\": 2}\nfor k in d:\n  show k\nfor x in [10, 20]:\n  show x\nfor ch in \"hi\":\n  show ch\n",
        "for",
    )
    .unwrap();
    assert_eq!(result.output, "a\nb\n10\n20\nh\ni\n");
}

#[test]
fn lists_and_dicts_compare_structurally() {
    let result = run_source(
        "show [1, [2]] == [1, [2]]\nshow {\"a\": 1} == {\"a\": 1}\nshow {\"a\": 1} == {\"a\": 2}\na = []\npush(a, a)\nb = []\npush(b, b)\nshow a == b\n",
        "equality",
    )
    .unwrap();
    assert_eq!(result.output, "true\ntrue\nfalse\ntrue\n");
}

#[test]
fn sort_rejects_mixed_number_and_string_lists() {
    let errors = run_source("show sort [1, \"a\"]\n", "sort").unwrap_err();
    assert_eq!(errors[0].code, "CHC302");
}

#[test]
fn not_binds_below_comparisons() {
    let result = run_source("show not 1 == 2\nshow not 1 == 1\n", "not").unwrap();
    assert_eq!(result.output, "true\nfalse\n");
}

#[test]
fn repeat_rejects_float_counts() {
    let errors = run_source("repeat 1.5 times:\n  show \"x\"\n", "repeat").unwrap_err();
    assert_eq!(errors[0].code, "CHC302");
}

#[test]
fn chained_comparisons_evaluate_each_operand_once_and_short_circuit() {
    let source = r#"
counter = [0]
func bump x:
  counter[0] = counter[0] + 1
  return x
show 1 < bump(2) < 3
show counter[0]
show 1 < bump(0) < 3
show counter[0]
show 1 < 0 < bump(2)
show counter[0]
"#;
    let result = run_source(source, "chain").unwrap();
    assert_eq!(result.output, "true\n1\nfalse\n2\nfalse\n2\n");
}

#[test]
fn await_is_rejected_in_sync_functions_but_allowed_at_top_level() {
    let errors = run_source("func f:\n  return await 1\n", "sync-await").unwrap_err();
    assert_eq!(errors[0].code, "CHC204");
    let result = run_source("show await 1\n", "top-await").unwrap();
    assert_eq!(result.output, "1\n");
}

#[test]
fn dictionary_assignment_accepts_string_keys() {
    let source =
        "d = {\"a\": 1}\nd[\"a\"] = 3\nd[\"b\"] = 2\nshow d[\"a\"]\nshow d[\"b\"]\nshow len(d)\n";
    let result = run_source(source, "dict-assignment").unwrap();
    assert_eq!(result.output, "3\n2\n2\n");
}
