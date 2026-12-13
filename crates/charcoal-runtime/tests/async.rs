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

#[test]
fn async_tasks_suspend_and_resume() {
    let result = run_source(
        "async func producer {\n  show \"producer\"\n  return 7\n}\nasync func consumer {\n  show \"consumer\"\n  v = await producer()\n  return v\n}\nshow await consumer()\n",
        "t",
    )
    .unwrap();
    assert_eq!(result.output, "consumer\nproducer\n7\n");
}

#[test]
fn cancelling_a_pending_future_stops_the_task() {
    let result = run_source(
        "async func waiter {\n  return await pending()\n}\nf = waiter()\ncancel(f)\ntry {\n  await f\n} catch e {\n  show \"cancelled\"\n}\n",
        "t",
    )
    .unwrap();
    assert_eq!(result.output, "cancelled\n");
}

#[test]
fn a_deadlocked_async_graph_is_reported() {
    let errors = run_source(
        "async func stuck {\n  return await pending()\n}\nshow await stuck()\n",
        "t",
    )
    .unwrap_err();
    assert!(errors.iter().any(|diagnostic| diagnostic.code == "CHC309"));
}

#[test]
fn unobserved_rejections_throw_chc307() {
    let errors = run_source(
        "async func boom { throw \"boom\" }\nboom()\nshow \"after\"\n",
        "t",
    )
    .unwrap_err();
    assert!(errors.iter().any(|diagnostic| diagnostic.code == "CHC307"));
}

#[test]
fn cancelling_a_suspended_task_cancels_its_callee() {
    let result = run_source(
        "async func inner { return await pending() }\nasync func outer {\n  f = inner()\n  return await f\n}\nasync func noop { return 0 }\ng = outer()\nshow await noop()\nshow cancel(g)\ntry {\n  await g\n} catch e {\n  show \"cancelled\"\n}\nshow \"after\"\n",
        "t",
    )
    .unwrap();
    assert_eq!(result.output, "0\ntrue\ncancelled\nafter\n");
}
