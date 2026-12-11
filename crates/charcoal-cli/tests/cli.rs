use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn run_hello_prints_and_exits_zero() {
    let mut cmd = Command::cargo_bin("charcoal").unwrap();
    cmd.args(["run", "examples/hello.coal"]);
    cmd.assert().success().stdout("Hello, CharCoal!\n");
}

#[test]
fn check_reports_json_diagnostic_and_exit_one() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("bad.coal");
    std::fs::write(&file, "show )\n").unwrap();
    let mut cmd = Command::cargo_bin("charcoal").unwrap();
    cmd.args(["check", "--json", file.to_str().unwrap()]);
    cmd.assert()
        .code(1)
        .stdout(predicate::str::contains("\"CHC002\""));
}

#[test]
fn build_command_produces_standalone_executable() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("hello.coal");
    std::fs::write(&src, "show \"built\"\n").unwrap();
    let app = dir.path().join("app");
    let mut build = Command::cargo_bin("charcoal").unwrap();
    build.args(["build", src.to_str().unwrap(), "-o", app.to_str().unwrap()]);
    build.assert().success();
    let mut run = Command::new(&app);
    run.assert().success().stdout("built\n");
}

#[test]
fn build_bytecode_and_run_it() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("hello.coal");
    std::fs::write(&src, "show \"bytecode\"\n").unwrap();
    let out = dir.path().join("hello.coalc");
    let mut build = Command::cargo_bin("charcoal").unwrap();
    build.args([
        "build",
        "--emit",
        "bytecode",
        src.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
    ]);
    build.assert().success();
    let mut run = Command::cargo_bin("charcoal").unwrap();
    run.args(["run", out.to_str().unwrap()]);
    run.assert().success().stdout("bytecode\n");
}

#[test]
fn new_project_creates_runnable_main() {
    let dir = tempfile::tempdir().unwrap();
    let mut new = Command::cargo_bin("charcoal").unwrap();
    new.current_dir(dir.path()).args(["new", "hello"]);
    new.assert().success();
    assert!(dir.path().join("hello/main.coal").is_file());
    let mut run = Command::cargo_bin("charcoal").unwrap();
    run.current_dir(dir.path()).args(["run", "hello"]);
    run.assert().success().stdout("Hello from hello!\n");
}

#[test]
fn compile_error_renders_code_frame() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("bad.coal");
    std::fs::write(&file, "show 1\nx = \n").unwrap();
    let mut cmd = Command::cargo_bin("charcoal").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .code(1)
        .stderr(predicate::str::contains("error[CHC002]"))
        .stderr(predicate::str::contains("-->"))
        .stderr(predicate::str::contains("^"))
        .stderr(predicate::str::contains("= Arabic:"));
}

#[test]
fn runtime_error_reports_line_and_stack() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("runtime.coal");
    std::fs::write(&file, "show \"a\"\nshow 1 / 0\n").unwrap();
    let mut cmd = Command::cargo_bin("charcoal").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .code(1)
        .stderr(predicate::str::contains("error[CHC301]"))
        .stderr(predicate::str::contains(":2:1"))
        .stderr(predicate::str::contains("stack: main"));
}
