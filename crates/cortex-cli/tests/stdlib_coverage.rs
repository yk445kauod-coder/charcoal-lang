use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;

#[test]
fn stdlib_surface_runs_end_to_end() {
    let dir = tempdir().unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        include_str!("fixtures/stdlib_coverage.cortex"),
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "main.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[255, 0, 0, 255]"));
}
