use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn run_hello_prints_and_exits_zero() {
    let mut cmd = Command::cargo_bin("epp").unwrap();
    cmd.args(["run", "examples/hello.epp"]);
    cmd.assert().success().stdout("Hello, E++!\n");
}

#[test]
fn check_reports_json_diagnostic_and_exit_one() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("bad.epp");
    std::fs::write(&file, "show )\n").unwrap();
    let mut cmd = Command::cargo_bin("epp").unwrap();
    cmd.args(["check", "--json", file.to_str().unwrap()]);
    cmd.assert()
        .code(1)
        .stdout(predicate::str::contains("\"EPP002\""));
}
