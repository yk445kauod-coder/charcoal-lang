mod support;

use support::run_with;

#[test]
fn byte_memory_limit_is_enforced() {
    let (_, result) = run_with(
        "s = repeat_text(\"xxxxxxxxxx\", 1000)\nshow len(s)\n",
        |vm| vm.set_memory_limit(2048),
    );
    assert_eq!(result.unwrap_err().code, "CTX310");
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
fn native_work_consumes_fuel() {
    let (_, result) = run_with("show len(range(0, 10000))\n", |vm| vm.set_fuel(100));
    assert_eq!(result.unwrap_err().code, "CTX301");
}
