use assert_cmd::Command;

#[test]
fn builds_and_runs_a_standalone_bundle() {
    let _ = Command::cargo_bin("epp").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("hello.epp");
    std::fs::write(&src, "show \"bundled\"\n").unwrap();
    let app = dir.path().join("app");
    let mut build = Command::cargo_bin("eppc").unwrap();
    build.args([
        "build",
        "--bytecode",
        src.to_str().unwrap(),
        "-o",
        app.to_str().unwrap(),
    ]);
    build.assert().success();
    let mut run = Command::new(&app);
    run.assert().success().stdout("bundled\n");
}
