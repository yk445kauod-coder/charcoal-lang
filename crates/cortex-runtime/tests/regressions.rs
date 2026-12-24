use cortex_bytecode::{FunctionProto, Module, Op};
use std::time::Duration;

use cortex_runtime::{RunOptions, compile_source, run_module, run_source, run_source_stdin_with};

fn cortex_path(path: &std::path::Path) -> String {
    // Windows paths contain backslashes, which Cortex string literals escape.
    path.display().to_string().replace('\\', "\\\\")
}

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
fn classes_inside_functions_and_brace_blocks_are_rejected() {
    let cases = [
        "func make {\n  class A:\n    func f:\n      return 1\n  return A()\n}\n",
        "if true { class A: func f: return 1 }\n",
    ];
    for source in cases {
        let diagnostics = compile_source(source, "nested").unwrap_err();
        assert_eq!(diagnostics[0].code, "CTX204", "{source:?}");
        assert!(diagnostics[0].message_en.contains("top level"));
    }
}

#[test]
fn function_locals_stay_local_to_each_call() {
    let result = run_source(
        r#"func f n {
  acc = n * 10
  if n > 0 {
    f(n - 1)
  }
  return acc
}
show f(2)
"#,
        "scope",
    )
    .unwrap();
    assert_eq!(result.output, "20\n");
    let diagnostics = compile_source(
        "func f {\n  y = 1\n  return y\n}\nshow f()\nshow y\n",
        "scope",
    )
    .unwrap_err();
    assert_eq!(diagnostics[0].code, "CTX003");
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
            param_names: Vec::new(),
            variadic: false,
            defaults: Vec::new(),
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

#[test]
fn copy_is_shallow_and_deepcopy_is_independent() {
    let result = run_source(
        r#"set flat to [1, 2]
set shallow to copy(flat)
shallow[0] = 9
show str(flat[0])
set nested to [{"x": 1}]
set deep to deepcopy(nested)
deep[0]["x"] = 2
show str(nested[0]["x"])
show str(deep[0]["x"])
"#,
        "copy",
    )
    .unwrap();
    assert_eq!(result.output, "1\n1\n2\n");
}

#[test]
fn overloaded_inequality_negates_equality() {
    let result = run_source(
        r#"class V:
  func init x:
    me.x = x
  func __eq__ o:
    return me.x == o.x
show str(V(1) != V(1))
show str(V(1) != V(2))
class W:
  func init x:
    me.x = x
  func __ne__ o:
    return me.x == o.x
show str(W(1) != W(1))
"#,
        "neq",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "false
true
true
"
    );
}

#[test]
fn deepcopy_handles_cycles_and_preserves_sharing() {
    let result = run_source(
        r#"set a to [1]
a.push(a)
set b to deepcopy(a)
show str(len(b))
show str(b[1][1][0])
set shared to [1]
set pair to [shared, shared]
set copied to deepcopy(pair)
copied[0][0] = 7
show str(copied[1][0])
set d to {"self": null}
d["self"] = d
set e to deepcopy(d)
show str(e["self"]["self"]["self"] == e)
"#,
        "deepcopy",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "2
1
7
true
"
    );
}

#[test]
fn transpose_swaps_rows_and_columns() {
    let result = run_source(
        "show transpose([1.0, 2.0, 3.0, 4.0, 5.0, 6.0], 2, 3)\n",
        "transpose",
    )
    .unwrap();
    assert_eq!(result.output, "[1.0, 4.0, 2.0, 5.0, 3.0, 6.0]\n");
}

#[test]
fn top_k_key_uses_the_key_function() {
    let result = run_source(
        r#"set rows to [{"v": 1}, {"v": 9}, {"v": 5}]
show str(top_k_key(rows, 1, lambda a: a["v"])[0]["v"])
"#,
        "top-k-key",
    )
    .unwrap();
    assert_eq!(result.output, "9\n");
}

#[test]
fn seeded_runs_are_deterministic_across_threads() {
    let source = "seed(99)\nset total to 0.0\nfor i from 0 to 49 {\n  set total to total + random()\n}\nshow str(total)\n";
    let handles: Vec<_> = (0..8)
        .map(|_| std::thread::spawn(move || run_source(source, "threaded-seed").unwrap().output))
        .collect();
    let outputs: Vec<String> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(
        outputs.iter().all(|output| output == &outputs[0]),
        "seeded runs diverged across threads: {outputs:?}"
    );
}

#[test]
fn seed_makes_random_reproducible_and_runs_differ_without_it() {
    let result = run_source(
        "seed(42)\nset first to random()\nseed(42)\nshow str(first == random())\n",
        "seed",
    )
    .unwrap();
    assert_eq!(result.output, "true\n");
    let first = run_source("show str(random())\n", "random-a").unwrap();
    let second = run_source("show str(random())\n", "random-b").unwrap();
    assert_ne!(first.output, second.output);
}

#[test]
fn flush_returns_null() {
    let result = run_source("show str(flush())\n", "flush").unwrap();
    assert_eq!(result.output, "null\n");
}

#[test]
fn canvas_save_writes_the_surface_to_disk() {
    let path = std::env::temp_dir().join(format!("cortex-canvas-{}.png", std::process::id()));
    let path_text = cortex_path(&path);
    let source = format!(
        "canvas_new(8, 8)\ncanvas_clear(255, 0, 0, 255)\nshow str(canvas_save(\"{path_text}\"))\n"
    );
    let result = run_source(&source, "canvas-save").unwrap();
    assert_eq!(result.output, "true\n");
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.len() > 8);
    let _ = std::fs::remove_file(path);
}

#[test]
fn without_key_returns_a_copy_instead_of_mutating() {
    let result = run_source(
        r#"set d to {"a": 1, "b": 2}
set e to without_key(d, "a")
show str(has_key(d, "a"))
show str(has_key(e, "a"))
show str(e["b"])
"#,
        "without-key",
    )
    .unwrap();
    assert_eq!(result.output, "true\nfalse\n2\n");
}

#[test]
fn ml_losses_optimizers_and_schedules() {
    let result = run_source(
        r#"show str(to_fixed(logsumexp([0.0, 0.0], 1, 2)[0], 6))
show str(to_fixed(cross_entropy([0.0, 0.0], [0.0], 1, 2), 6))
show str(to_fixed(mse([1.0, 2.0], [1.0, 4.0]), 6))
show str(sgd_update([1.0, 2.0], [0.5, 0.5], 0.1))
show str(to_fixed(lr_step(1.0, 3, 0.5, 2), 6))
show str(to_fixed(lr_cosine(1.0, 0, 10, 0.0), 6))
show str(to_fixed(clip_grad_norm([3.0, 4.0], 1.0)[0], 6))
show str(to_fixed(clip_grad_norm([3.0, 4.0], 1.0)[1], 6))
show str(len(adam_update([1.0], [0.1], [0.0], [0.0], 1, 0.001)))
"#,
        "ml-helpers",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "0.693147\n0.693147\n2.000000\n[0.95, 1.95]\n0.500000\n1.000000\n0.600000\n0.800000\n3\n"
    );
}

#[test]
fn dataloader_and_itertools_helpers() {
    let result = run_source(
        r#"show str(batch([1, 2, 3], 2))
show str(split_dataset([1, 2, 3, 4], 0.5))
show str(count_by([{"k": "a"}, {"k": "a"}, {"k": "b"}], lambda r: r["k"]))
show str(group_by([{"k": "a"}, {"k": "b"}], lambda r: r["k"]))
show str(chain([[1, 2], [3, 4]]))
show str(product([1, 2], [3, 4]))
show str(combinations([1, 2, 3], 2))
show str(zip_longest([1], [2, 3], 0))
"#,
        "dataloader",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "[[1, 2], [3]]\n[[1, 2], [3, 4]]\n{\"a\": 2, \"b\": 1}\n{\"a\": [{\"k\": \"a\"}], \"b\": [{\"k\": \"b\"}]}\n[1, 2, 3, 4]\n[[1, 3], [1, 4], [2, 3], [2, 4]]\n[[1, 2], [1, 3], [2, 3]]\n[[1, 2], [0, 3]]\n"
    );
}

#[test]
fn float_checkpoints_round_trip() {
    let path = std::env::temp_dir().join(format!("cortex-floats-{}.bin", std::process::id()));
    let path_text = cortex_path(&path);
    let source = format!(
        "save_floats(\"{path_text}\", [1.5, -2.25, 0.0])\nshow str(load_floats(\"{path_text}\"))\n"
    );
    let result = run_source(&source, "checkpoint").unwrap();
    assert_eq!(result.output, "[1.5, -2.25, 0.0]\n");
    let _ = std::fs::remove_file(path);
}

#[test]
fn seeded_initialisers_are_reproducible() {
    let result = run_source(
        r#"seed(11)
set a to xavier_uniform(2, 3)
seed(11)
set b to xavier_uniform(2, 3)
show str(a == b)
show str(len(kaiming_uniform(2, 3)))
show str(len(rand_matrix(2, 2, -1.0, 1.0)))
show str(abs(normal_random(0.0, 1.0)) >= 0.0)
"#,
        "initialisers",
    )
    .unwrap();
    assert_eq!(result.output, "true\n6\n4\ntrue\n");
}

#[test]
fn keyed_state_checkpoints_round_trip() {
    let path = std::env::temp_dir().join(format!("cortex-state-{}.bin", std::process::id()));
    let path_text = cortex_path(&path);
    let source = format!(
        "save_state(\"{path_text}\", {{\"w\": [1.0, 2.5], \"b\": [0.5]}})\nset s to load_state(\"{path_text}\")\nshow str(s[\"w\"])\nshow str(s[\"b\"])\n"
    );
    let result = run_source(&source, "state-checkpoint").unwrap();
    assert_eq!(result.output, "[1.0, 2.5]\n[0.5]\n");
    let _ = std::fs::remove_file(path);
}

#[test]
fn checkpoint_loaders_reject_crafted_lengths() {
    let dir = std::env::temp_dir();
    let cases: [(&str, Vec<u8>, &str); 4] = [
        (
            "evil-count.bin",
            [b"CXS1".as_slice(), &0xFFFF_FFFFu32.to_le_bytes()].concat(),
            "load_state",
        ),
        (
            "evil-value.bin",
            [
                b"CXS1".as_slice(),
                &1u32.to_le_bytes(),
                &1u32.to_le_bytes(),
                b"a",
                &u64::MAX.to_le_bytes(),
            ]
            .concat(),
            "load_state",
        ),
        (
            "evil-floats.bin",
            [b"CXF1".as_slice(), &u64::MAX.to_le_bytes()].concat(),
            "load_floats",
        ),
        (
            "truncated.bin",
            [
                b"CXS1".as_slice(),
                &1u32.to_le_bytes(),
                &1u32.to_le_bytes(),
                b"a",
            ]
            .concat(),
            "load_state",
        ),
    ];
    for (name, bytes, loader) in cases {
        let path = dir.join(format!("cortex-{name}-{}", std::process::id()));
        std::fs::write(&path, &bytes).unwrap();
        let source = format!("show {loader}(\"{}\")\n", cortex_path(&path));
        let errors = run_source(&source, "checkpoint-lengths").unwrap_err();
        assert_eq!(errors[0].code, "CTX311", "{name}: {}", errors[0].message_en);
        let _ = std::fs::remove_file(path);
    }
}

#[test]
fn datetime_parse_and_format_round_trip() {
    let result = run_source(
        r#"set t to parse_time("2026-09-30T12:00:00Z")
show format_epoch(t, "%Y-%m-%dT%H:%M:%SZ")
show str(time_diff(time_add(t, 86400), t))
show str(parse_time("2026-09-30 12:00:00", "Africa/Cairo") < t)
"#,
        "datetime",
    )
    .unwrap();
    assert_eq!(result.output, "2026-09-30T12:00:00Z\n86400\ntrue\n");
}

#[test]
fn format_epoch_rejects_invalid_specifiers() {
    for format in ["%Q", "%E", "%O", "abc%"] {
        let source = format!("show format_epoch(0, \"{format}\")\n");
        let errors = run_source(&source, "format-epoch").unwrap_err();
        assert_eq!(errors[0].code, "CTX302", "{format:?}");
        assert!(errors[0].message_en.contains("invalid strftime"));
    }
    let errors = run_source("show format_epoch(0, 1)\n", "format-epoch").unwrap_err();
    assert_eq!(errors[0].code, "CTX302");
    assert!(errors[0].message_en.contains("string format"));
    let result = run_source("show format_epoch(0, \"%% %Y\")\n", "format-epoch").unwrap();
    assert_eq!(result.output, "% 1970\n");
}

#[test]
fn parse_args_handles_long_short_and_boolean_flags() {
    let result = run_source(
        r#"set p to parse_args(["--n", "3", "--verbose", "file.cortex"], {"n": 0, "verbose": false, "name": "x"})
show str(p["n"])
show str(p["verbose"])
show str(p["positional"])
show str(p["help"])
set q to parse_args(["--no-verbose", "-n", "5"], {"n": 0, "verbose": false})
show str(q["verbose"])
show str(q["n"])
"#,
        "parse-args",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "3\ntrue\n[\"file.cortex\"]\nfalse\nfalse\n5\n"
    );
}

#[cfg(unix)]
#[test]
fn process_and_logging_helpers_work() {
    let log = std::env::temp_dir().join(format!("cortex-log-{}.txt", std::process::id()));
    let log_text = cortex_path(&log);
    let source = format!(
        r#"log_to_file("{log_text}")
log_info("hello")
set r to run_process("/bin/echo", ["hi"])
show str(r["status"])
show trim(r["stdout"])
show str(len(cwd()) > 0)
"#
    );
    let result = run_source(&source, "process-log").unwrap();
    assert_eq!(result.output, "0\nhi\ntrue\n");
    let contents = std::fs::read_to_string(&log).unwrap();
    assert!(contents.contains("INFO hello"), "{contents}");
    let _ = std::fs::remove_file(log);
}

#[test]
fn bitwise_operators_follow_c_precedence() {
    let result = run_source(
        "show str(6 & 3)\nshow str(6 | 3)\nshow str(6 ^ 3)\nshow str(1 << 4)\nshow str(-8 >> 1)\nshow str(~0)\nshow str(1 | 2 ^ 3 & 1 << 1)\n",
        "bitwise",
    )
    .unwrap();
    assert_eq!(result.output, "2\n7\n5\n16\n-4\n-1\n1\n");
}

#[test]
fn conditional_expressions_choose_one_branch() {
    let result = run_source(
        r#"show str(1 if true else 2)
show str(1 if false else 2)
set x to 5
show "big" if x > 3 else "small"
show str((1 if false else 2) if true else 3)
set hits to 0
func bump n {
  set hits to hits + 1
  return n
}
show str(bump(1) if true else bump(2))
show str(hits)
"#,
        "conditional-expression",
    )
    .unwrap();
    assert_eq!(result.output, "1\n2\nbig\n2\n1\n1\n");
}

#[test]
fn method_syntax_binds_the_receiver_to_builtins_and_classes() {
    let result = run_source(
        r#"show "abc".upper()
set xs to [1]
xs.push(2)
show str(xs)
show str([3, 1, 2].len())
class Counter {
  func init start {
    me.value = start
  }
  func bump by {
    me.value = me.value + by
    return me.value
  }
}
set counter to Counter(10)
show str(counter.bump(5))
show str(counter.bump(1))
"#,
        "method-syntax",
    )
    .unwrap();
    assert_eq!(result.output, "ABC\n[1, 2]\n3\n15\n16\n");
}

#[test]
fn tuple_unpacking_assigns_each_target_once() {
    let result = run_source(
        r#"set a, b to [1, 2]
show str(a) + ":" + str(b)
a, b = [3, 4]
show str(a) + ":" + str(b)
func pair {
  return [5, 6]
}
set x, y to pair()
show str(x) + ":" + str(y)
set xs to [0, 0]
set xs[0], xs[1] to [7, 8]
show str(xs)
func local {
  set p, q to [9, 10]
  return str(p + q)
}
show local()
"#,
        "tuple-unpacking",
    )
    .unwrap();
    assert_eq!(result.output, "1:2\n3:4\n5:6\n[7, 8]\n19\n");
}

#[test]
fn comprehensions_build_lists_and_dicts() {
    let result = run_source(
        r#"set doubled to [x * 2 for x in [1, 2, 3]]
show str(doubled)
set evens to [x for x in range(6) if x % 2 == 0]
show str(evens)
set table to {x: x * x for x in [1, 2, 3]}
show str(table[3])
set letters to [c for c in "abc"]
show str(letters)
set filtered to {x: x for x in [1, 2, 3, 4] if x > 2}
show str(filtered)
"#,
        "comprehensions",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "[2, 4, 6]\n[0, 2, 4]\n9\n[\"a\", \"b\", \"c\"]\n{3: 3, 4: 4}\n"
    );
}

#[test]
fn soft_keywords_can_be_used_as_identifiers() {
    let result = run_source(
        r#"set at to 5
set less to 2
set time to 3
set each to 4
set more to at + less + time + each
show str(more)
func at x {
  return x * 2
}
show str(at(3))
class Box {
  func init at {
    me.at = at
  }
  func less {
    return me.at - 1
  }
}
set b to Box(9)
show str(b.less())
"#,
        "soft-keywords",
    )
    .unwrap();
    assert_eq!(result.output, "14\n6\n8\n");
}

#[test]
fn decorators_wrap_functions_and_classes() {
    let result = run_source(
        r#"func add_one f {
  return lambda x: f(x) + 1
}
@add_one
func double x {
  return x * 2
}
show str(double(3))
func keep c {
  return c
}
@keep
class Box {
  func init n {
    me.n = n
  }
  func get {
    return me.n
  }
}
show str(Box(5).get())
"#,
        "decorators",
    )
    .unwrap();
    assert_eq!(result.output, "7\n5\n");
}

#[test]
fn variadic_parameters_collect_extra_arguments() {
    let result = run_source(
        r#"func total first *rest {
  set sum to first
  for x in rest {
    sum = sum + x
  }
  return sum
}
show str(total(1, 2, 3, 4))
func all *parts {
  return parts
}
show str(all(5, 6))
set f to total
show str(f(10, 20))
class Adder {
  func init base {
    me.base = base
  }
  func add *rest {
    set sum to me.base
    for x in rest {
      sum = sum + x
    }
    return sum
  }
}
show str(Adder(100).add(1, 2, 3))
"#,
        "variadic",
    )
    .unwrap();
    assert_eq!(result.output, "10\n[5, 6]\n30\n106\n");
}

#[test]
fn operator_overloading_dispatches_to_dunder_methods() {
    let result = run_source(
        r#"class V {
  func init x {
    me.x = x
  }
  func __add__ other {
    return V(me.x + other.x)
  }
  func __eq__ other {
    return me.x == other.x
  }
  func __lt__ other {
    return me.x < other.x
  }
  func __radd__ other {
    return V(other + me.x)
  }
}
set a to V(1)
set b to V(2)
show str((a + b).x)
show str(a == b)
show str(a < b)
show str(b > a)
show str((1 + a).x)
"#,
        "operators",
    )
    .unwrap();
    assert_eq!(result.output, "3\nfalse\ntrue\ntrue\n2\n");
}

#[test]
fn sets_are_hash_backed_and_preserve_insertion_order() {
    let result = run_source(
        r#"set s to {1, 2, 2, 3}
show str(s)
show str(2 in s)
s.add(4)
show str(s)
show str(s.contains(4))
show str(s.remove(1))
show str(s)
show str(s.len)
show str(len(s))
show str(set_union({1, 2}, {2, 3}))
show str(set_intersect({1, 2, 3}, {2, 3, 4}))
show str(set_diff({1, 2, 3}, {2}))
show str({x * 2 for x in [1, 2, 3]})
show str(set([3, 1, 3, 2]))
show str(values({7, 8}))
show str(type(s))
"#,
        "sets",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "{1, 2, 3}\ntrue\n{1, 2, 3, 4}\ntrue\ntrue\n{2, 3, 4}\n3\n3\n{1, 2, 3}\n{2, 3}\n{1, 3}\n{2, 4, 6}\n{3, 1, 2}\n[7, 8]\nset\n"
    );
}

#[test]
fn default_parameter_values_fill_missing_arguments() {
    let result = run_source(
        r#"func greet name greeting="Hello" {
  return greeting + " " + name
}
show greet("Ali")
show greet("Ali", "Hi")
func add a b=10 {
  return a + b
}
show str(add(5))
show str(add(5, 2))
func mix(a, b=2, *rest) {
  set sum to a + b
  for x in rest {
    sum = sum + x
  }
  return sum
}
show str(mix(1))
show str(mix(1, 3, 4, 5))
class C {
  func init x=1 {
    me.x = x
  }
  func plus n=5 {
    return me.x + n
  }
}
show str(C().plus())
show str(C(10).plus(2))
set f to lambda a b=3: a + b
show str(f(1))
show str(f(1, 2))
"#,
        "defaults",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "Hello Ali\nHi Ali\n15\n7\n3\n13\n6\n12\n4\n3\n"
    );
}

#[test]
fn padding_truncates_multi_character_fill() {
    let result = run_source(
        r#"show "[" + pad_left("a", 5, "xy") + "]"
show "[" + pad_right("a", 5, "xy") + "]"
show str(len(pad_left("a", 5, "xy")))
show str(len(pad_right("a", 5, "xy")))
show "[" + pad_left("abc", 2, "xy") + "]"
show "[" + pad_left("a", 5, "أب") + "]"
"#,
        "pad-fill",
    )
    .unwrap();
    assert_eq!(result.output, "[xyxya]\n[axyxy]\n5\n5\n[abc]\n[أبأبa]\n");
}

#[test]
fn deserialized_sets_deduplicate_elements() {
    let result = run_source(
        r#"s = deserialize("{\"$\":\"set\",\"v\":[{\"$\":\"int\",\"v\":1},{\"$\":\"int\",\"v\":1}]}")
show str(len(s))
t = deserialize("{\"$\":\"set\",\"v\":[{\"$\":\"list\",\"v\":[]},{\"$\":\"list\",\"v\":[]}]}")
show str(len(t))
"#,
        "set-deserialize",
    )
    .unwrap();
    assert_eq!(result.output, "1\n1\n");
}

#[test]
fn set_operations_accept_lists_and_sets() {
    let result = run_source(
        r#"show {1, 2}.union([2, 3])
show {1, 2}.intersect([2, 3])
show {1, 2}.difference([2, 3])
show [1, 2].union({2, 3})
show [1, 2].intersect({2, 3})
show [1, 2].difference({2, 3})
"#,
        "set-operands",
    )
    .unwrap();
    assert_eq!(result.output, "{1, 2, 3}\n{2}\n{1}\n[1, 2, 3]\n[2]\n[1]\n");
    let errors = run_source("show set_union({1, 2}, 5)\n", "set-operands").unwrap_err();
    assert_eq!(errors[0].code, "CTX302");
    assert!(errors[0].message_en.contains("second argument"));
}

#[test]
fn compound_bitwise_assignments_update_targets() {
    let result = run_source(
        r#"x = 6
x &= 3
show str(x)
x |= 8
show str(x)
x ^= 1
show str(x)
x <<= 2
show str(x)
x >>= 1
show str(x)
set y to 1
set y |= 6
show str(y)
a = [5]
a[0] <<= 2
show str(a[0])
"#,
        "bitwise-assign",
    )
    .unwrap();
    assert_eq!(result.output, "2\n10\n11\n44\n22\n7\n20\n");
}

#[test]
fn unpacking_requires_matching_length() {
    for source in [
        "a, b = [1, 2, 3]\n",
        "a, b, c = [1, 2]\n",
        "a, b = \"abc\"\n",
    ] {
        let errors = run_source(source, "unpack").unwrap_err();
        assert_eq!(errors[0].code, "CTX302", "{source:?}");
        assert!(
            errors[0].message_en.contains("expected"),
            "unexpected message: {}",
            errors[0].message_en
        );
    }
    let result = run_source("set a, b to [1, 2]\nshow str(a + b)\n", "unpack").unwrap();
    assert_eq!(result.output, "3\n");
}

#[test]
fn non_trailing_defaults_are_rejected() {
    for source in [
        "func f a=1 b {\n  return b\n}\n",
        "func f(a=1, b) {\n  return b\n}\n",
        "class C {\n  func m a=1 b {\n    return b\n  }\n}\n",
    ] {
        let diagnostics = compile_source(source, "default-order").unwrap_err();
        assert_eq!(diagnostics[0].code, "CTX204", "{source:?}");
        assert!(
            diagnostics[0].message_en.contains("trailing"),
            "unexpected message: {}",
            diagnostics[0].message_en
        );
    }
}

#[test]
fn repeat_negative_count_reports_the_valid_range() {
    for source in ["repeat_text(\"ab\", -1)\n", "repeat_list([1], -1)\n"] {
        let errors = run_source(source, "repeat-negative").unwrap_err();
        assert_eq!(errors[0].code, "CTX314");
        assert!(
            errors[0].message_en.contains("between 0 and 1000000"),
            "unexpected message: {}",
            errors[0].message_en
        );
    }
}

#[test]
fn html_unescape_decodes_numeric_and_named_entities() {
    let result = run_source(
        "show html_unescape(\"&#65;&#x41;&apos;&nbsp;&amp;lt;\")\n",
        "html-entities",
    )
    .unwrap();
    assert_eq!(result.output, "AA'\u{00a0}&lt;\n");
}

#[test]
fn csv_empty_fields_round_trip_and_empty_rows_are_rejected() {
    let result = run_source(
        "show csv_parse(csv_stringify([[\"\"]])) == [[\"\"]]\n\
         show csv_parse(csv_stringify([[\"a\"], [\"\"]])) == [[\"a\"], [\"\"]]\n",
        "csv-empty",
    )
    .unwrap();
    assert_eq!(result.output, "true\ntrue\n");
    let errors = run_source("show csv_stringify([[]])\n", "csv-empty-row").unwrap_err();
    assert_eq!(errors[0].code, "CTX302");
    for source in [
        "show csv_parse(\"\\\"a\\\"b\")\n",
        "show csv_parse(\"\\\"a\")\n",
        "show csv_parse(\"a\\\"b\")\n",
    ] {
        let errors = run_source(source, "csv-malformed").unwrap_err();
        assert_eq!(errors[0].code, "CTX302", "unexpected error for {source}");
    }
}

#[test]
fn inclusive_for_range_handles_the_i64_maximum() {
    let result = run_source(
        "set out to []\nfor i from 1 to 3 { push(out, i) }\nshow out\n",
        "for-inclusive",
    )
    .unwrap();
    assert_eq!(result.output, "[1, 2, 3]\n");
    let errors = run_source(
        "for i from 0 to 9223372036854775807 { break }\n",
        "for-limit",
    )
    .unwrap_err();
    assert_eq!(errors[0].code, "CTX314");
}

#[test]
fn format_time_rejects_invalid_strftime_specifiers() {
    for format in ["%Q", "%", "%E", "%J"] {
        let source = format!("show format_time(\"UTC\", 0, \"{format}\")\n");
        let errors = run_source(&source, "format-time").unwrap_err();
        assert_eq!(errors[0].code, "CTX302", "unexpected error for {format}");
    }
}

#[test]
fn long_inheritance_chains_still_find_base_methods() {
    let mut source = "class C0 {\n  func f {\n    return 7\n  }\n}\n".to_string();
    for index in 1..150 {
        source.push_str(&format!("class C{index} inherit C{} {{\n}}\n", index - 1));
    }
    source.push_str("show C149().f()\n");
    let result = run_source(&source, "deep-inheritance").unwrap();
    assert_eq!(result.output, "7\n");
}

#[test]
fn match_supports_list_and_dict_literal_patterns() {
    let source = "match [1, 2] {\n  [1, 2]: show \"L\"\n  [2, 1]: show \"X\"\n  else: show \"E\"\n}\nmatch {\"a\": 1} {\n  {\"a\": 1}: show \"D\"\n  else: show \"E\"\n}\n";
    let result = run_source(source, "match-literals").unwrap();
    assert_eq!(result.output, "L\nD\n");
}

#[test]
fn at_exit_hooks_run_after_success_and_failure() {
    let result = run_source(
        "func first { show \"first\" }\nfunc second { show \"second\" }\nat_exit(first)\nat_exit(second)\nshow \"main\"\n",
        "at-exit-ok",
    )
    .unwrap();
    assert_eq!(result.output, "main\nsecond\nfirst\n");

    let failure = run_source(
        "func cleanup { show \"cleanup\" }\nat_exit(cleanup)\nshow \"before\"\nthrow \"boom\"\n",
        "at-exit-error",
    )
    .unwrap_err();
    let output = failure
        .iter()
        .find_map(|diagnostic| diagnostic.hint.as_deref())
        .unwrap_or_default();
    assert!(output.is_empty() || output.contains("stack:"));
    assert_eq!(failure[0].code, "CTX307");
}

#[test]
fn at_exit_rejects_non_callables_and_fails_when_a_hook_throws() {
    let error = run_source("at_exit(5)\nshow \"unreachable\"\n", "at-exit-type").unwrap_err();
    assert_eq!(error[0].code, "CTX302");

    let error = run_source(
        "func bad { throw \"hook failed\" }\nat_exit(bad)\nshow \"main\"\n",
        "at-exit-throw",
    )
    .unwrap_err();
    assert_eq!(error[0].code, "CTX307");
}

#[test]
fn decimal_arithmetic_is_exact() {
    let result = run_source(
        r#"show str(decimal("0.1") + decimal("0.2"))
show str(decimal("19.99") * 3)
show str(decimal("0.1") + decimal("0.2") == decimal("0.3"))
show str(decimal("1.00") == decimal("1"))
show type(decimal("1"))
show str(decimal("1.5") < decimal("2"))
show str(decimal("2") ** 10)
show str(decimal(json_parse("19.99")) * 3)
"#,
        "decimal",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "0.3\n59.97\ntrue\ntrue\ndecimal\ntrue\n1024\n59.97\n"
    );
}

#[test]
fn decimal_division_powers_and_errors() {
    let result = run_source(
        r#"show str(decimal("1") / decimal("4"))
show str(decimal("2") ** -2)
show str(decimal("-2") ** 3)
show str(decimal("7") // 2)
show str(decimal("7") % 2)
"#,
        "decimal-ops",
    )
    .unwrap();
    assert_eq!(result.output, "0.25\n0.25\n-8\n3\n1\n");
    let result = run_source(
        r#"show str(decimal("922337204") / decimal("1"))
show str(decimal("1") / decimal("8"))
show str(decimal("1") / decimal("3"))
show str(decimal("-1") % decimal("3"))
show str(decimal("-1") // decimal("3"))
show str(abs(decimal("-1.20")))
show str(min(decimal("1.20"), decimal("1.30")))
show str(max(decimal("1.20"), decimal("1.30")))
show str(sort([decimal("1.20"), decimal("0.9"), decimal("1.3")]))
show str(round(decimal("1.234"), 2))
show str(to_fixed(decimal("1.5"), 2))
"#,
        "decimal-builtins",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "922337204\n0.125\n0.3333333333\n2\n-1\n1.20\n1.20\n1.30\n[0.9, 1.20, 1.3]\n1.23\n1.50\n"
    );
    let error = run_source(
        "show str(decimal(\"2\") ** decimal(\"0.5\"))\n",
        "decimal-fractional-power",
    )
    .unwrap_err();
    assert_eq!(error[0].code, "CTX302");
    assert!(
        error[0].message_en.contains("integer") || error[0].message_en.contains("float"),
        "{:?}",
        error[0].message_en
    );
    let error = run_source("show str(decimal(\"abc\"))\n", "decimal-error").unwrap_err();
    assert_eq!(error[0].code, "CTX302");
}

#[test]
fn fake_now_overrides_and_restores_the_clock() {
    let result = run_source(
        "show str(now_s())\nprevious = fake_now(1700000000000)\nshow str(now_s())\nshow str(fake_now(previous) == 1700000000000)\nshow str(now_s() > 1700000000)\n",
        "fake-now",
    )
    .unwrap();
    let lines: Vec<&str> = result.output.lines().collect();
    assert_eq!(lines[1], "1700000000");
    assert_eq!(lines[2], "true");
    assert_eq!(lines[3], "true");
}

#[test]
fn p3_numeric_and_collection_guards() {
    let result = run_source(
        r#"show str(sort_locale(["z", "a"], "fr"))
show str(sort_locale(["Z", "a"], "en-US", true))
show str(sort([2.0, float("nan"), 1.0]))
show str(sort_desc([2.0, float("nan"), 1.0]))
"#,
        "p3-sort",
    )
    .unwrap();
    assert_eq!(
        result.output,
        "[\"a\", \"z\"]\n[\"a\", \"Z\"]\n[1.0, 2.0, NaN]\n[NaN, 2.0, 1.0]\n"
    );

    for (source, code) in [
        ("show int(9223372036854775808.0)\n", "CTX301"),
        ("show int(1e300)\n", "CTX301"),
        ("show time_add(9223372036854775807, 1)\n", "CTX301"),
        ("show time_diff(-9223372036854775807 - 1, 1)\n", "CTX301"),
        ("show csv_parse(\"a,b\\n1,2,3\\n\", true)\n", "CTX302"),
    ] {
        let error = run_source(source, "p3-error").unwrap_err();
        assert_eq!(error[0].code, code, "{source}");
    }

    let result = run_source("show csv_parse(\"a,b\\n1,2\\n\\n\")\n", "p3-csv-ragged").unwrap();
    assert_eq!(
        result.output,
        "[[\"a\", \"b\"], [\"1\", \"2\"], [\"\", \"\"]]\n"
    );
}
