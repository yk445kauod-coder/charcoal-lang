mod support;

use support::run_with;

#[test]
fn byte_memory_limit_is_enforced() {
    let (_, result) = run_with(
        "s = repeat_text(\"xxxxxxxxxx\", 1000)\nshow len(s)\n",
        |vm| vm.set_memory_limit(2048),
    );
    let error = result.unwrap_err();
    assert_eq!(error.code, "CTX310");
    assert!(error.message_en.contains("2048 bytes"));
    assert!(error.message_en.contains("--heap"));
}

#[test]
fn growing_a_dict_counts_toward_memory() {
    let (_, result) = run_with(
        "d = {}\ni = 0\nwhile i < 1000:\n  d[str(i)] = i\n  i = i + 1\nshow len(d)\n",
        |vm| vm.set_memory_limit(1024),
    );
    assert_eq!(result.unwrap_err().code, "CTX310");
}

#[test]
fn deep_recursion_reports_stack_overflow() {
    let (_, result) = run_with("func f n:\n  return f(n + 1)\nshow f 0\n", |_| {});
    let error = result.unwrap_err();
    assert_eq!(error.code, "CTX312");
    assert!(error.message_en.contains("stack overflow"));
    assert!(error.stack.len() <= 51, "stack trace must be capped");
    assert!(
        error
            .stack
            .iter()
            .any(|frame| frame.contains("frames omitted"))
    );
}
