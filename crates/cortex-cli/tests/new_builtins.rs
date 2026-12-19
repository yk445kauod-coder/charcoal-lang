use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;

#[test]
fn new_builtins_match_their_documented_values() {
    let dir = tempdir().unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        include_str!("fixtures/new_builtins.cortex"),
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "main.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains("new builtins: 27 checks passed"));
}

#[test]
fn fmt_check_uses_the_default_indent() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("wide.cortex");
    std::fs::write(&file, "func a x {\n        return x\n}\n").unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["fmt", "--check", "wide.cortex"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("need formatting"));

    std::fs::write(&file, "func a x {\n  return x\n}\n").unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["fmt", "--check", "wide.cortex"])
        .assert()
        .success();
}

#[test]
fn assert_message_reaches_the_error() {
    let dir = tempdir().unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "assert(1 == 2, \"sum broke\")\n",
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "main.cortex"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("assertion failed: sum broke"));
}

#[test]
fn collection_cap_reports_the_numbers() {
    let dir = tempdir().unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "show str(range(0, 2000000))\n",
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "main.cortex"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("2000000 items, limit 1000000"));
}
