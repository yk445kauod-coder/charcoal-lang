mod support;
use support::{Value, run};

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
    assert_eq!(err.unwrap_err().code, "EPP301");
}

#[test]
fn integer_overflow_is_a_language_error() {
    let (_, err) = run("show 9223372036854775807 + 1\n");
    assert_eq!(err.unwrap_err().code, "EPP301");
}
