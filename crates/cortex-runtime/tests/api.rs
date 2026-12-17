use cortex_runtime::{
    ReplSession, RunOptions, compile_source, run_module, run_module_capture, run_module_stdin,
    run_module_stdin_with, run_module_with_host, run_source, run_source_capture, run_source_repl,
    run_source_stdin, run_source_stdin_with, run_source_with_host,
};
use cortex_vm::Host;

struct NullHost;

impl Host for NullHost {
    fn write(&mut self, _text: &str) {}
    fn read_line(&mut self, _prompt: &str) -> Option<String> {
        None
    }
}

#[test]
fn every_public_run_entry_point_agrees() {
    let source = "show 2 + 2\n";
    let options = RunOptions::default();

    assert_eq!(run_source(source, "main").unwrap().output, "4\n");
    assert_eq!(run_source_capture(source, "main").unwrap().output, "4\n");
    assert_eq!(run_source_stdin(source, "main").unwrap().output, "4\n");
    assert_eq!(
        run_source_stdin_with(source, "main", options.clone())
            .unwrap()
            .output,
        "4\n"
    );

    let module = compile_source(source, "main").unwrap();
    assert_eq!(run_module(module.clone()).unwrap().output, "4\n");
    assert_eq!(run_module_capture(module.clone()).unwrap().output, "4\n");
    assert_eq!(run_module_stdin(module.clone()).unwrap().output, "4\n");
    assert_eq!(
        run_module_stdin_with(module.clone(), options.clone())
            .unwrap()
            .output,
        "4\n"
    );
    assert!(run_source_with_host(source, "main", Box::new(NullHost), options.clone()).is_ok());
    assert!(run_module_with_host(module, Box::new(NullHost), options).is_ok());
}

#[test]
fn repl_session_keeps_limits_and_reports_values_and_errors() {
    let options = RunOptions {
        fuel: 1000,
        max_heap_bytes: 64 * 1024,
        ..RunOptions::default()
    };
    let mut session = ReplSession::with_options("<repl>", options);

    let result = session.eval("1 + 1", "<repl>").unwrap();
    assert_eq!(result.value.as_deref(), Some("2"));

    let failure = session
        .eval("for i from 0 to 1000000 {\n  set x to i\n}", "<repl>")
        .unwrap_err();
    assert!(failure.diagnostics.iter().any(|d| d.code == "CTX301"));

    session.clear();
    assert_eq!(session.eval("show 3", "<repl>").unwrap().output, "3\n");

    assert!(run_source_repl("1 + 2", "<repl>").unwrap().value.is_some());
}
