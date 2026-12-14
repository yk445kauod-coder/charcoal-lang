use assert_cmd::Command;

#[test]
fn builds_and_runs_a_standalone_bundle() {
    let _ = Command::cargo_bin("charcoal").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("hello.coal");
    std::fs::write(&src, "show \"bundled\"\n").unwrap();
    let app = dir.path().join("app");
    let mut build = Command::cargo_bin("charcoalc").unwrap();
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

#[test]
fn bundle_forwards_program_arguments() {
    let _ = Command::cargo_bin("charcoal").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("args.coal");
    std::fs::write(&src, "a = args()\nshow len(a)\nshow a[0]\n").unwrap();
    let app = dir.path().join("app");
    let mut build = Command::cargo_bin("charcoalc").unwrap();
    build.args([
        "build",
        "--bytecode",
        src.to_str().unwrap(),
        "-o",
        app.to_str().unwrap(),
    ]);
    build.assert().success();
    let mut run = Command::new(&app);
    run.args(["first", "second"]);
    run.assert().success().stdout("2\nfirst\n");
}

#[test]
fn bundle_honours_exit_code() {
    let _ = Command::cargo_bin("charcoal").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("bye.coal");
    std::fs::write(&src, "show \"bye\"\nexit(4)\n").unwrap();
    let app = dir.path().join("app");
    let mut build = Command::cargo_bin("charcoalc").unwrap();
    build.args([
        "build",
        "--bytecode",
        src.to_str().unwrap(),
        "-o",
        app.to_str().unwrap(),
    ]);
    build.assert().success();
    let mut run = Command::new(&app);
    run.assert().code(4).stdout("bye\n");
}
