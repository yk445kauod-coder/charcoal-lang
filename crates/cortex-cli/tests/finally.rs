use assert_cmd::Command;
use predicates::prelude::*;

fn run_source(source: &str) -> assert_cmd::assert::Assert {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("case.cortex");
    std::fs::write(&file, source).unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .args(["run", file.to_str().unwrap()])
        .assert()
}

#[test]
fn error_in_else_still_runs_finally() {
    run_source(
        "try {\n  show \"body\"\n} catch e {\n  show \"caught\"\n} else {\n  show 1 / 0\n} finally {\n  show \"cleanup\"\n}\n",
    )
    .failure()
    .stdout("body\ncleanup\n")
    .stderr(predicate::str::contains("error[CTX301]"));
}

#[test]
fn error_in_else_can_be_caught_outside_the_finally() {
    run_source(
        "try {\n  try {\n    show \"body\"\n  } catch e {\n    show \"caught\"\n  } else {\n    show 1 / 0\n  } finally {\n    show \"cleanup\"\n  }\n} catch e {\n  show error_code(e)\n}\nshow \"after\"\n",
    )
    .success()
    .stdout("body\ncleanup\nCTX301\nafter\n");
}

#[test]
fn error_in_inner_finally_still_runs_outer_finally_on_return() {
    run_source(
        "func f() {\n  try {\n    try {\n      return 1\n    } finally {\n      show \"inner\"\n      show 1 / 0\n    }\n  } finally {\n    show \"outer\"\n  }\n}\nshow f()\n",
    )
    .failure()
    .stdout("inner\nouter\n")
    .stderr(predicate::str::contains("error[CTX301]"));
}

#[test]
fn error_in_inner_finally_still_runs_outer_finally_on_break() {
    run_source(
        "for i in [1] {\n  try {\n    try {\n      break\n    } finally {\n      show \"inner\"\n      show 1 / 0\n    }\n  } finally {\n    show \"outer\"\n  }\n}\nshow \"done\"\n",
    )
    .failure()
    .stdout("inner\nouter\n")
    .stderr(predicate::str::contains("error[CTX301]"));
}

#[test]
fn error_in_inner_finally_still_runs_outer_finally_on_continue() {
    run_source(
        "for i in [1, 2] {\n  try {\n    try {\n      continue\n    } finally {\n      show \"inner\"\n      show 1 / 0\n    }\n  } finally {\n    show \"outer\"\n  }\n}\nshow \"done\"\n",
    )
    .failure()
    .stdout("inner\nouter\n")
    .stderr(predicate::str::contains("error[CTX301]"));
}
