mod support;
use std::cell::RefCell;
use std::rc::Rc;

use charcoal_bytecode::compile_with_source;
use charcoal_syntax::lexer::lex;
use charcoal_syntax::parser::parse;
use charcoal_vm::Vm;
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
    assert_eq!(err.unwrap_err().code, "CHC301");
}

#[test]
fn integer_overflow_is_a_language_error() {
    let (_, err) = run("show 9223372036854775807 + 1\n");
    assert_eq!(err.unwrap_err().code, "CHC301");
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
    assert_eq!(vm.run().unwrap_err().code, "CHC303");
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
    let (out, result) = crate::support::run(
        "match \"x\" {\n  1: show \"one\"\n  else: show \"many\"\n}\n",
    );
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
