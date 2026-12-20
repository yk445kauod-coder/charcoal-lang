use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn harness_sessions_snapshots_and_rollback() {
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["pkg", "install", "harness"])
        .assert()
        .success();
    std::fs::write(
        project.join("main.cortex"),
        r#"use harness
set root to "."
harness_session_new(root, "s1", "test")
show harness_session_append(root, "s1", "user", "hello")
show harness_session_resume(root, "s1")["messages"][0]["content"]
show harness_approval({"allow": ["read_file"]}, "read_file")
show harness_approval({"deny": ["run_process"]}, "run_process")
write_file(root + "/notes.txt", "one")
write_file(root + "/keep.txt", "keep")
harness_snapshot(root, "before")
write_file(root + "/notes.txt", "two")
write_file(root + "/new.txt", "new")
remove_file(root + "/keep.txt")
harness_snapshot(root, "after")
set changes to harness_diff_snapshots(root, "before", "after")
show sort(changes["added"])
show sort(changes["removed"])
show sort(changes["changed"])
harness_rollback(root, "before")
show read_file(root + "/notes.txt")
show read_file(root + "/keep.txt")
show file_exists(root + "/new.txt")
show len(harness_events(root)) > 0
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains("1\nhello\nallow\ndeny\n"))
        .stdout(predicate::str::contains("[\"new.txt\"]"))
        .stdout(predicate::str::contains("[\"keep.txt\"]"))
        .stdout(predicate::str::contains("[\"notes.txt\"]"))
        .stdout(predicate::str::contains("one\nkeep\nfalse\ntrue\n"));
}
