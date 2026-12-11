mod support;
use support::run;

#[test]
fn runs_recursive_fib() {
    let src =
        "func fib n:\n  if n < 2:\n    return n\n  return fib(n - 1) + fib(n - 2)\nshow fib 10\n";
    let (out, _) = run(src);
    assert_eq!(out, "55\n");
}

#[test]
fn arity_mismatch_is_a_language_error() {
    let (_, err) = run("func f a:\n  return a\nshow f 1 2\n");
    assert_eq!(err.unwrap_err().code, "EPP302");
}

#[test]
fn deep_recursion_is_bounded() {
    let (_, err) = run("func f n:\n  return f(n + 1)\nshow f 0\n");
    assert_eq!(err.unwrap_err().code, "EPP303");
}
