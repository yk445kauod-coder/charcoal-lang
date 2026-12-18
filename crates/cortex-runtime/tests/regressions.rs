use cortex_bytecode::{FunctionProto, Module, Op};
use std::time::Duration;

use cortex_runtime::{RunOptions, compile_source, run_module, run_source, run_source_stdin_with};

#[test]
fn crlf_sources_lex_and_run() {
    let result = run_source("show 1\r\nshow 2\r\n", "crlf").unwrap();
    assert_eq!(result.output, "1\n2\n");
}

#[test]
fn hex_decode_multibyte_input_returns_an_error_instead_of_panicking() {
    let diagnostics = run_source("show hex_decode(\"é\")\n", "hex").unwrap_err();
    assert_eq!(diagnostics[0].code, "CTX302");
}

#[test]
fn functions_inside_top_level_blocks_are_rejected() {
    let diagnostics = compile_source(
        "if true:\n  func helper x:\n    return x\nshow helper(1)\n",
        "nested",
    )
    .unwrap_err();
    assert_eq!(diagnostics[0].code, "CTX204");
}

#[test]
fn classes_inside_top_level_blocks_are_rejected() {
    let diagnostics = compile_source(
        "if true:\n  class A:\n    func f:\n      return 1\n",
        "nested",
    )
    .unwrap_err();
    assert_eq!(diagnostics[0].code, "CTX204");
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
    assert_eq!(diagnostics[0].code, "CTX204");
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
        "show [1, [2]] == [1, [2]]\nshow {\"a\": 1} == {\"a\": 1}\nshow {\"a\": 1} == {\"a\": 2}\na = [0]\na[0] = a\nb = [0]\nb[0] = b\nshow a == b\nshow a == [0]\n",
        "equality",
    )
    .unwrap();
    assert_eq!(result.output, "true\ntrue\nfalse\ntrue\nfalse\n");
}

#[test]
fn sort_rejects_mixed_number_and_string_lists() {
    let errors = run_source("show sort [1, \"a\"]\n", "sort").unwrap_err();
    assert_eq!(errors[0].code, "CTX302");
}

#[test]
fn not_binds_below_comparisons() {
    let result = run_source("show not 1 == 2\nshow not 1 == 1\n", "not").unwrap();
    assert_eq!(result.output, "true\nfalse\n");
}

#[test]
fn repeat_rejects_float_counts() {
    let errors = run_source("repeat 1.5 times:\n  show \"x\"\n", "repeat").unwrap_err();
    assert_eq!(errors[0].code, "CTX302");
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
    assert_eq!(errors[0].code, "CTX204");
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

#[test]
fn gcd_and_lcm_reject_the_minimum_integer_instead_of_panicking() {
    let source = "i = -9223372036854775807 - 1\ngcd(i, 0)\n";
    let errors = run_source(source, "gcd-min").unwrap_err();
    assert_eq!(errors[0].code, "CTX301");
    let source = "i = -9223372036854775807 - 1\nlcm(i, 1)\n";
    let errors = run_source(source, "lcm-min").unwrap_err();
    assert_eq!(errors[0].code, "CTX301");
}

#[test]
fn base64_decode_rejects_a_single_trailing_character() {
    let errors = run_source("base64_decode(\"A\")\n", "base64-short").unwrap_err();
    assert_eq!(errors[0].code, "CTX302");
}

#[test]
fn random_int_handles_the_full_integer_range() {
    let source = "i = -9223372036854775807 - 1\nj = 9223372036854775807\nx = random_int(i, j)\nshow type x\n";
    let result = run_source(source, "random-full-range").unwrap();
    assert_eq!(result.output, "int\n");
}

#[test]
fn shifts_reject_counts_outside_zero_to_sixty_three() {
    let errors = run_source("shift_left(1, 64)\n", "shift-64").unwrap_err();
    assert_eq!(errors[0].code, "CTX302");
    let errors = run_source("shift_right(1, -1)\n", "shift-negative").unwrap_err();
    assert_eq!(errors[0].code, "CTX302");
}

#[test]
fn split_rejects_more_than_one_million_parts_before_allocating() {
    let source = "s = repeat_text(\"a\", 500001)\nt = concat(s, s)\nsplit(t, \"\")\n";
    let errors = run_source(source, "split-too-large").unwrap_err();
    assert_eq!(errors[0].code, "CTX301");
}

#[test]
fn for_over_a_huge_string_is_rejected_before_allocating_characters() {
    let source = "s = repeat_text(\"a\", 500001)\nt = concat(s, s)\nfor ch in t:\n  show ch\n";
    let errors = run_source(source, "for-huge-string").unwrap_err();
    assert_eq!(errors[0].code, "CTX301");
}

#[test]
fn comparator_errors_propagate_through_sort_by() {
    let source = "func bad a b {\n  throw \"boom\"\n}\ntry {\n  sort_by([1, 2], bad)\n} catch err {\n  show err\n}\n";
    let result = run_source(source, "sort-error").unwrap();
    assert_eq!(result.output, "boom\n");
}

#[test]
fn inconsistent_comparators_do_not_panic_the_host() {
    let source = "func weird a b {\n  if a == b { return 0 }\n  return 1\n}\nshow len(sort_by([1, 2, 3, 4], weird))\n";
    let result = run_source(source, "sort-inconsistent").unwrap();
    assert_eq!(result.output, "4\n");
}

#[test]
fn sort_by_rejects_async_comparators() {
    let source = "async func cmp a b {\n  return 0\n}\ntry {\n  sort_by([1, 2], cmp)\n} catch err {\n  show err\n}\n";
    let result = run_source(source, "sort-async").unwrap();
    assert!(
        result
            .output
            .contains("callback must be a synchronous function")
    );
}

#[test]
fn sort_by_rejects_async_bound_methods() {
    let source = "class Sorter {\n  async func cmp a b {\n    return 0\n  }\n}\ns = Sorter()\ntry {\n  sort_by([1, 2], s.cmp)\n} catch err {\n  show err\n}\n";
    let result = run_source(source, "sort-async-bound").unwrap();
    assert!(
        result
            .output
            .contains("callback must be a synchronous function")
    );
}

#[test]
fn sort_by_rejects_non_callable_comparators() {
    let source = "try {\n  sort_by([1, 2], 3)\n} catch err {\n  show err\n}\n";
    let result = run_source(source, "sort-non-callable").unwrap();
    assert!(result.output.contains("callable comparator"));
}

#[test]
fn sort_by_rejects_non_numeric_comparator_results() {
    let source = "func bad a b {\n  return \"x\"\n}\ntry {\n  sort_by([2, 1], bad)\n} catch err {\n  show err\n}\n";
    let result = run_source(source, "sort-bad-result").unwrap();
    assert!(result.output.contains("negative, zero or positive number"));
}

#[test]
fn callbacks_can_catch_their_own_errors() {
    let source = "func cmp a b {\n  try {\n    throw \"boom\"\n  } catch err {\n  }\n  return 0\n}\nshow sort_by([2, 1], cmp)\n";
    let result = run_source(source, "sort-catch").unwrap();
    assert_eq!(result.output, "[2, 1]\n");
}

#[test]
fn callback_timeout_is_catchable_by_the_caller() {
    let source = "func spin a b {\n  i = 0\n  while i < 100000000 {\n    i = i + 1\n  }\n  return 0\n}\ntry {\n  sort_by([2, 1], spin)\n} catch err {\n  show err\n}\n";
    let result = run_source_stdin_with(
        source,
        "sort-timeout",
        RunOptions {
            timeout: Some(Duration::from_millis(5)),
            ..RunOptions::default()
        },
    )
    .unwrap();
    assert!(result.output.contains("timed out"));
}

#[test]
fn timeout_and_integer_overflow_have_distinct_codes() {
    let timeout = run_source_stdin_with(
        "while true {\n  set i to 1\n}\n",
        "timeout-code",
        RunOptions {
            timeout: Some(Duration::from_millis(5)),
            ..RunOptions::default()
        },
    )
    .unwrap_err();
    assert_eq!(timeout.diagnostics[0].code, "CTX313");

    let overflow = run_source("show 9223372036854775807 + 1\n", "overflow-code").unwrap_err();
    assert_eq!(overflow[0].code, "CTX301");
}

#[test]
fn callback_heap_limit_is_catchable_by_the_caller() {
    let source = "func grow a b {\n  x = range(0, 1000000)\n  return 0\n}\ntry {\n  sort_by([2, 1], grow)\n} catch err {\n  show err\n}\n";
    let result = run_source_stdin_with(
        source,
        "sort-heap",
        RunOptions {
            max_heap_bytes: 1_000_000,
            ..RunOptions::default()
        },
    )
    .unwrap();
    assert!(result.output.contains("heap memory limit"));
}

#[test]
fn type_names_cover_container_callable_and_class_values() {
    let source = "func f {\n  return 1\n}\nclass C {\n  func m {\n    return 1\n  }\n}\nasync func task {\n  return 1\n}\nc = C()\nshow type({})\nshow type(f)\nshow type(C)\nshow type(c)\nshow type(c.m)\nshow type(task())\n";
    let result = run_source(source, "type-names").unwrap();
    assert_eq!(
        result.output,
        "dict\nfunction\nclass\ninstance\nfunction\nfuture\n"
    );
}
