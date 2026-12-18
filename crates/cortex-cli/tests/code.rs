use assert_cmd::Command;

#[test]
fn code_prints_a_summary() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "show 1\nshow 2\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["code", file.to_str().unwrap()]);
    cmd.assert()
        .success()
        .stdout(predicates::str::contains("3 lines"));
}

#[test]
fn code_writes_a_png_frame() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    let png = dir.path().join("frame.png");
    std::fs::write(&file, "show \"مرحبا\"\nset x to 42\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args([
        "code",
        file.to_str().unwrap(),
        "--png",
        png.to_str().unwrap(),
        "--wrap",
    ]);
    cmd.assert()
        .success()
        .stdout(predicates::str::contains("wrote"));
    let image = image::open(&png).unwrap();
    assert_eq!(image.width(), 900);
    assert_eq!(image.height(), 560);
}

#[test]
fn test_timeout_marks_a_sleeping_test_failed() {
    let dir = tempfile::tempdir().unwrap();
    let tests = dir.path().join("tests");
    std::fs::create_dir(&tests).unwrap();
    std::fs::write(tests.join("slow_test.cortex"), "sleep(5)\nshow 1\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["test", dir.path().to_str().unwrap(), "--test-timeout", "1"]);
    cmd.assert()
        .code(1)
        .stdout(predicates::str::contains("FAILED"));
}
