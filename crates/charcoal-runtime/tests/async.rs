use charcoal_runtime::run_source;

#[test]
fn async_function_returns_awaitable_future() {
    let result = run_source(
        "async func add a b:\n  return a + b\nf = add(2, 3)\nshow f\nshow await f\n",
        "t",
    )
    .unwrap();
    assert_eq!(result.output, "<future>\n5\n");
}

#[test]
fn await_works_inside_expressions_and_methods() {
    let result = run_source(
        "class Calc:\n  async func add a b:\n    return a + b\nc = Calc()\nshow 1 + await c.add(2, 3)\n",
        "t",
    )
    .unwrap();
    assert_eq!(result.output, "6\n");
}

#[test]
fn await_non_future_is_identity() {
    let result = run_source("show await 7\n", "t").unwrap();
    assert_eq!(result.output, "7\n");
}
