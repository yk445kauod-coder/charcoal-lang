mod support;
use support::run;

#[test]
fn builds_and_indexes_lists_and_dicts() {
    let (out, _) = run("xs = [10, 20, 30]\nshow xs[1]\nd = {\"a\": 1}\nshow d[\"a\"]\n");
    assert_eq!(out, "20\n1\n");
}

#[test]
fn index_assignment_mutates_in_place() {
    let (out, _) = run("xs = [1, 2]\nxs[0] = 9\nshow xs\n");
    assert_eq!(out, "[9, 2]\n");
}

#[test]
fn arabic_string_indexing_uses_scalar_values() {
    let (out, _) = run("s = \"مرحبا\"\nshow s[0]\nshow len s\n");
    assert_eq!(out, "م\n5\n");
}

#[test]
fn out_of_range_index_is_a_language_error() {
    let (_, err) = run("show [1][4]\n");
    assert_eq!(err.unwrap_err().code, "CTX304");
}
