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
    assert_eq!(errors[0].code, "CTX314");
}

#[test]
fn for_over_a_huge_string_is_rejected_before_allocating_characters() {
    let source = "s = repeat_text(\"a\", 500001)\nt = concat(s, s)\nfor ch in t:\n  show ch\n";
    let errors = run_source(source, "for-huge-string").unwrap_err();
    assert_eq!(errors[0].code, "CTX314");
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

#[test]
fn multiline_strings_and_line_continuation_parse() {
    let result = run_source(
        "set text to \"\"\"line1\nline2\"\"\"\nshow text\nshow 1 +\n  2\n",
        "multiline",
    )
    .unwrap();
    assert_eq!(result.output, "line1\nline2\n3\n");
}

#[test]
fn functions_can_update_existing_globals() {
    let result = run_source(
        "set count to 0\nfunc inc {\n  set count to count + 1\n}\ninc()\ninc()\nshow str(count)\n",
        "globals",
    )
    .unwrap();
    assert_eq!(result.output, "2\n");
}

#[test]
fn parenthesized_parameters_and_reserved_word_errors() {
    let result = run_source(
        "func add(a, b) {\n  return a + b\n}\nshow str(add(1, 2))\n",
        "paren-params",
    )
    .unwrap();
    assert_eq!(result.output, "3\n");

    let diagnostics = compile_source("func set {\n  return 1\n}\n", "reserved").unwrap_err();
    assert!(
        diagnostics[0].message_en.contains("reserved word"),
        "{:?}",
        diagnostics[0]
    );
}

#[test]
fn math_rounding_and_vector_builtins_work() {
    let result = run_source(
        "show str(round(1.2345, 2))\nshow str(tanh(0.0))\nshow str(erf(1.0))\nshow str(pow(2, 10))\nshow str(v_add([1, 2], [3, 4]))\nshow str(v_scale([1, 2], 2))\nshow str(v_sum([1, 2, 3]))\nshow str(matmul_f64([0.1], [1.0], 1, 1, 1))\n",
        "math-vectors",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "1.23\n0.0\n0.8427007929497149\n1024.0\n[4.0, 6.0]\n[2.0, 4.0]\n6.0\n[0.1]\n"
    );
}

#[test]
fn collection_transforms_accept_named_functions() {
    let result = run_source(
        "func double x {\n  return x * 2\n}\nfunc even x {\n  return x % 2 == 0\n}\nfunc add a b {\n  return a + b\n}\nshow str(map([1, 2, 3], \"double\"))\nshow str(filter([1, 2, 3, 4], \"even\"))\nshow str(reduce([1, 2, 3], \"add\", 0))\nfunc n_of item {\n  return item[\"n\"]\n}\nshow str(sort_desc([{\"n\": 1}, {\"n\": 3}], n_of))\n",
        "transforms",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "[2, 4, 6]\n[2, 4]\n6\n[{\"n\": 3}, {\"n\": 1}]\n"
    );
}

#[test]
fn text_number_helpers_and_assertion_messages() {
    let result = run_source(
        "show str(is_number(\"20\"))\nshow str(is_number(\"2o\"))\nshow str(to_number(\"2.5\"))\nshow \"[\" + trim_start(\"  x\") + \"]\"\n",
        "text-helpers",
    )
    .unwrap();
    assert_eq!(result.output, "true\nfalse\n2.5\n[x]\n");

    let diagnostics = run_source("assert(1 == 2, \"one is not two\")\n", "assert-msg").unwrap_err();
    assert_eq!(diagnostics[0].code, "CTX306");
    assert!(diagnostics[0].message_en.contains("one is not two"));
}

#[test]
fn hashing_and_identifiers_are_deterministic_or_well_formed() {
    let result = run_source(
        "show sha256(\"x\")\nshow hmac_sha256(\"k\", \"m\")\nshow str(len(uuid()))\nshow str(len(random_bytes(8)))\nshow str(secure_compare(\"a\", \"a\"))\n",
        "crypto",
    )
    .unwrap();
    assert!(
        result
            .output
            .contains("2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881")
    );
    assert!(
        result
            .output
            .contains("b60090e3052297aeb5a080889ce2fc4bca957e756faeb4df7d31800ca1e771ec")
    );
    assert!(result.output.contains("\n36\n8\ntrue\n"));
}

#[test]
fn capacity_errors_use_ctx314_and_name_the_limit() {
    let diagnostics = run_source("show len(range(0, 1000001))\n", "cap").unwrap_err();
    assert_eq!(diagnostics[0].code, "CTX314");
    assert!(diagnostics[0].message_en.contains("1000000"));
}

#[test]
fn local_time_tracks_cairo_daylight_saving() {
    let result = run_source(
        r#"show local_time("Africa/Cairo", 1768435200)["offset_minutes"]
show local_time("Africa/Cairo", 1790769600)["offset_minutes"]
show local_time("UTC", 0)["offset_minutes"]
show format_time("Africa/Cairo", 1790769600, "%Y-%m-%d %H:%M")
"#,
        "timezone",
    )
    .unwrap();
    assert_eq!(result.output, "120\n180\n0\n2026-09-30 15:00\n");
}

#[test]
fn unknown_timezone_is_a_type_error() {
    let diagnostics = run_source(r#"show local_time("Mars/Olympus", 0)"#, "timezone").unwrap_err();
    assert_eq!(diagnostics[0].code, "CTX302");
    assert!(diagnostics[0].message_en.contains("Mars/Olympus"));
}

#[test]
fn adding_a_function_value_suggests_calling_it() {
    let diagnostics = run_source(
        "func screen_text { return \"hello\" }\nshow screen_text + \"\\n\"\n",
        "function-hint",
    )
    .unwrap_err();
    assert_eq!(diagnostics[0].code, "CTX302");
    assert!(
        diagnostics[0]
            .message_en
            .contains("did you mean `screen_text()`")
    );
}

#[test]
fn in_operator_covers_lists_strings_and_dicts() {
    let result = run_source(
        r#"set xs to [1, 2, 3]
show str(2 in xs) + " " + str(4 in xs) + " " + str(4 not in xs)
show str("bc" in "abcd") + " " + str("z" not in "abcd")
set d to {"a": 1}
show str("a" in d) + " " + str("b" in d)
"#,
        "membership",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "true false true
true true
true false
"
    );
}

#[test]
fn in_operator_rejects_a_non_collection_right_operand() {
    let diagnostics = run_source("show str(2 in 3)\n", "membership").unwrap_err();
    assert_eq!(diagnostics[0].code, "CTX302");
    assert!(diagnostics[0].message_en.contains("list, dict or string"));
}

#[test]
fn range_accepts_a_single_end_argument() {
    let result = run_source("show str(range(3))\nshow str(range(2, 4))\n", "range").unwrap();
    assert_eq!(result.output, "[0, 1, 2]\n[2, 3]\n");
}

#[test]
fn fstrings_interpolate_expressions_and_escapes() {
    let result = run_source(
        "set x to 5\nset name to \"Cortex\"\nshow f\"x={x}, {name}!\"\nshow f\"{{literal}} {x + 1}\"\n",
        "fstring",
    )
    .unwrap();
    assert_eq!(result.output, "x=5, Cortex!\n{literal} 6\n");
}

#[test]
fn top_k_returns_highest_items_by_comparator() {
    let result = run_source(
        r#"func asc a b { return a["v"] - b["v"] }
set rows to [{"v": 1}, {"v": 9}, {"v": 5}]
show str(sort_by(rows, asc)[0]["v"])
show str(top_k(rows, 1, asc)[0]["v"])
"#,
        "top-k",
    )
    .unwrap();
    assert_eq!(result.output, "1\n9\n");
}

#[test]
fn slice_syntax_supports_omitted_and_negative_bounds() {
    let result = run_source(
        r#"set xs to [0, 1, 2, 3, 4]
show str(xs[1:3]) + "|" + str(xs[:2]) + "|" + str(xs[3:]) + "|" + str(xs[-2:])
show "abcdef"[1:4]
"#,
        "slice",
    )
    .unwrap();
    assert_eq!(result.output, "[1, 2]|[0, 1]|[3, 4]|[3, 4]\nbcd\n");
}

#[test]
fn lambda_expressions_work_as_callbacks_and_closures() {
    let result = run_source(
        r#"set double to lambda x: x * 2
show str(double(5))
show str(map([1, 2, 3], lambda x: x + 1))
show str(filter([1, 2, 3, 4], lambda x: x % 2 == 0))
show str(reduce([1, 2, 3], lambda a b: a + b, 0))
func make_adder n {
  return lambda x: x + n
}
set add5 to make_adder(5)
show str(add5(3))
"#,
        "lambda",
    )
    .unwrap();
    assert_eq!(result.output, "10\n[2, 3, 4]\n[2, 4]\n6\n8\n");
}

#[test]
fn lambda_expressions_work_as_sort_comparators() {
    let result = run_source(
        r#"set rows to [{"v": 1}, {"v": 9}, {"v": 5}]
show str(sort_by(rows, lambda a b: b["v"] - a["v"])[0]["v"])
show str(top_k(rows, 1, lambda a b: a["v"] - b["v"])[0]["v"])
"#,
        "lambda-sort",
    )
    .unwrap();
    assert_eq!(result.output, "9\n9\n");
}

#[test]
fn norms_accept_the_optional_epsilon_argument() {
    let result = run_source(
        "show layer_norm([1.0, 2.0], [1.0, 1.0], [0.0, 0.0], 1, 2)\n\
         show layer_norm([1.0, 2.0], [1.0, 1.0], [0.0, 0.0], 1, 2, 0.00001)\n\
         show rms_norm([1.0, 2.0], [1.0, 1.0], 1, 2)\n\
         show rms_norm([1.0, 2.0], [1.0, 1.0], 1, 2, 0.00001)\n",
        "norm-epsilon",
    )
    .unwrap();
    let lines: Vec<&str> = result.output.lines().collect();
    assert_eq!(lines.len(), 4, "{}", result.output);
    assert_eq!(lines[0], lines[1]);
    assert_eq!(lines[2], lines[3]);
}
