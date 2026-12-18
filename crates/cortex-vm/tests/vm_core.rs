mod support;
use std::cell::RefCell;
use std::rc::Rc;

use cortex_bytecode::compile_with_source;
use cortex_syntax::lexer::lex;
use cortex_syntax::parser::parse;
use cortex_vm::Vm;
use support::{Capture, Value, run};

#[test]
fn runs_arithmetic_and_show() {
    let (out, value) = run("show 1 + 2 * 3\n");
    assert_eq!(out, "7\n");
    assert_eq!(value.unwrap(), Value::Null);
}

#[test]
fn runs_if_while_and_for() {
    let (out, _) = run("x = 0\nwhile x < 3:\n  show x\n  x = x + 1\nfor i in [7,8]:\n  show i\n");
    assert_eq!(out, "0\n1\n2\n7\n8\n");
}

#[test]
fn division_by_zero_is_a_language_error() {
    let (_, err) = run("show 1 / 0\n");
    assert_eq!(err.unwrap_err().code, "CTX301");
}

#[test]
fn integer_overflow_is_a_language_error() {
    let (_, err) = run("show 9223372036854775807 + 1\n");
    assert_eq!(err.unwrap_err().code, "CTX301");
}

#[test]
fn debug_hook_observes_source_lines() {
    let parsed = parse(lex("show 1\nshow 2\n", 0).tokens, 0);
    let module = compile_with_source(&parsed.program, "test", "show 1\nshow 2\n").expect("compile");
    let capture = Capture::default();
    let mut vm = Vm::new(module, Box::new(capture));
    let lines = Rc::new(RefCell::new(Vec::new()));
    let seen = lines.clone();
    vm.set_debug_hook(Box::new(move |_, _, line| {
        seen.borrow_mut().push(line);
        true
    }));
    assert!(vm.run().is_ok());
    let lines = lines.borrow();
    assert!(lines.contains(&1));
    assert!(lines.contains(&2));
}

#[test]
fn debug_hook_can_stop_execution() {
    let parsed = parse(lex("show 1\nshow 2\n", 0).tokens, 0);
    let module = compile_with_source(&parsed.program, "test", "show 1\nshow 2\n").expect("compile");
    let capture = Capture::default();
    let mut vm = Vm::new(module, Box::new(capture));
    vm.set_debug_hook(Box::new(|_, _, _| false));
    assert_eq!(vm.run().unwrap_err().code, "CTX303");
}

#[test]
fn match_runs_the_first_matching_arm() {
    let (out, result) = crate::support::run(
        "match 2 {\n  1: show \"one\"\n  2: show \"two\"\n  3: show \"three\"\n  else: show \"many\"\n}\n",
    );
    assert!(result.is_ok());
    assert_eq!(out, "two\n");
}

#[test]
fn match_uses_else_when_nothing_matches() {
    let (out, result) =
        crate::support::run("match \"x\" {\n  1: show \"one\"\n  else: show \"many\"\n}\n");
    assert!(result.is_ok());
    assert_eq!(out, "many\n");
}

#[test]
fn match_without_else_does_nothing_when_nothing_matches() {
    let (out, result) = crate::support::run("match 9 {\n  1: show \"one\"\n}\nshow \"done\"\n");
    assert!(result.is_ok());
    assert_eq!(out, "done\n");
}

#[test]
fn match_evaluates_its_subject_once() {
    let (out, result) = crate::support::run(
        "func probe {\n  show \"once\"\n  return 1\n}\nmatch probe() {\n  1: show \"hit\"\n}\n",
    );
    assert!(result.is_ok());
    assert_eq!(out, "once\nhit\n");
}

#[test]
fn match_arms_can_return_and_continue() {
    let (out, result) = crate::support::run(
        "func label value {\n  match value {\n    1: return \"one\"\n    else: return \"other\"\n  }\n}\nshow label(1)\nfor i in [1, 2] {\n  match i {\n    1: continue\n    else: show i\n  }\n}\nshow \"done\"\n",
    );
    assert!(result.is_ok());
    assert_eq!(out, "one\n2\ndone\n");
}

#[test]
fn value_formatting_and_truthiness_cover_every_kind() {
    let (out, value) = run(
        "show [1, 2]\nshow {\"a\": 1}\nshow true\nshow null\nfunc f {\n  return 1\n}\nshow f\nshow str(f)\nclass C {\n}\nshow C\nshow C()\n",
    );
    assert!(value.is_ok());
    assert!(out.contains("[1, 2]"));
    assert!(out.contains("{\"a\": 1}"));
    assert!(out.contains("<function>"));
    assert!(out.contains("<class C>"));
    assert!(out.contains("<C instance>"));
}

#[test]
fn runtime_errors_cover_arithmetic_comparison_index_and_len_paths() {
    for (source, code) in [
        ("show 1 % 0\n", "CTX301"),
        ("show 1.0 / 0.0\n", "CTX301"),
        ("show -\"a\"\n", "CTX302"),
        ("show \"a\" < 1\n", "CTX302"),
        ("show [1][\"a\"]\n", "CTX302"),
        ("show 1[0]\n", "CTX302"),
        ("show len()\n", "CTX302"),
        ("show len(1)\n", "CTX302"),
        ("show [1][5]\n", "CTX304"),
        ("show {\"a\": 1}[\"b\"]\n", "CTX304"),
        ("show {\"a\": 1}.b\n", "CTX304"),
    ] {
        let (_, error) = run(source);
        assert_eq!(error.unwrap_err().code, code, "{source}");
    }
}

#[test]
fn vm_inspection_helpers_are_safe_without_a_frame() {
    let parsed = parse(lex("show 1\n", 0).tokens, 0);
    let module = compile_with_source(&parsed.program, "test", "show 1\n").expect("compile");
    let mut vm = Vm::new(module, Box::new(Capture::default()));
    assert!(vm.heap_bytes() > 0);
    assert!(vm.local_value(0).is_none());
    assert!(!vm.set_local_value(0, Value::Int(1)));
    assert!(vm.is_truthy(Value::Int(1)));
    vm.write_output("ignored");
    assert_eq!(vm.value_to_string(Value::Null), "null");
}

#[test]
fn debug_hook_can_inspect_and_mutate_state() {
    let source = "g = 1\nfunc f x {\n  y = x + 1\n  show y\n}\nf(2)\n";
    let parsed = parse(lex(source, 0).tokens, 0);
    let module = compile_with_source(&parsed.program, "test", source).expect("compile");
    let mut vm = Vm::new(module, Box::new(Capture::default()));
    vm.set_debug_hook(Box::new(|vm, _, _| {
        let locals = vm.locals_snapshot();
        assert_eq!(locals.len(), vm.locals_values_snapshot().len());
        if let Some((index, _)) = locals.first() {
            assert!(vm.local_value(*index).is_some());
            assert!(vm.set_local_value(*index, Value::Int(7)));
        }
        let _ = vm.stack_snapshot();
        assert!(!vm.backtrace().is_empty());
        assert_eq!(vm.function_name(u32::MAX), "?");
        if vm.global_value("g").is_some() {
            assert!(vm.globals_snapshot().iter().any(|(name, _)| name == "g"));
            assert!(
                vm.globals_values_snapshot()
                    .iter()
                    .any(|(name, _)| name == "g")
            );
            assert!(vm.set_global_value("g", Value::Int(2)));
        }
        assert!(!vm.set_global_value("missing", Value::Int(2)));
        true
    }));
    vm.run().unwrap();
    assert_eq!(vm.global_value("g"), Some(Value::Int(2)));
}

#[test]
fn a_panicking_native_becomes_a_catchable_internal_error() {
    let (_, err) = support::run_with("show boom()\n", |vm| {
        vm.register_native("boom", 0, |_, _| panic!("deliberate native panic"));
    });
    let err = err.unwrap_err();
    assert_eq!(err.code, "CTX399");
    assert!(err.message_en.contains("boom"), "{}", err.message_en);
    assert!(
        err.message_en.contains("deliberate native panic"),
        "{}",
        err.message_en
    );
}

#[test]
fn a_panicking_native_can_be_caught_by_cortex_code() {
    let (out, value) =
        support::run_with("try {\n  show boom()\n} catch e {\n  show e\n}\n", |vm| {
            vm.register_native("boom", 0, |_, _| panic!("deliberate native panic"));
        });
    assert!(value.is_ok());
    assert!(out.contains("CTX399"), "{out}");
}
