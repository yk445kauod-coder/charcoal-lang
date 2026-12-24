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
fn finally_runs_after_normal_completion_and_catch() {
    run_source(
        "try {\n  show \"body\"\n} catch e {\n  show \"caught\"\n} finally {\n  show \"cleanup\"\n}\n",
    )
    .success()
    .stdout("body\ncleanup\n");
}

#[test]
fn finally_runs_without_catch_and_after_a_caught_error() {
    run_source(
        "try {\n  show 1 / 0\n} catch e {\n  show error_code(e)\n} finally {\n  show \"cleanup\"\n}\nshow \"done\"\n",
    )
    .success()
    .stdout("CTX301\ncleanup\ndone\n");
}

#[test]
fn try_finally_without_catch_propagates_the_error() {
    run_source("try {\n  show 1 / 0\n} finally {\n  show \"cleanup\"\n}\n")
        .failure()
        .stdout("cleanup\n")
        .stderr(predicate::str::contains("error[CTX301]: division by zero"));
}

#[test]
fn finally_runs_before_reraising_from_catch() {
    run_source(
        "try {\n  show 1 / 0\n} catch e {\n  throw e\n} finally {\n  show \"cleanup\"\n}\nshow \"unreachable\"\n",
    )
    .failure()
    .stdout("cleanup\n")
    .stderr(predicate::str::contains("error[CTX301]: division by zero"));
}

#[test]
fn reraise_preserves_code_kind_and_payload() {
    run_source(
        "try {\n  try {\n    char_at(\"abc\", 99)\n  } catch inner {\n    throw inner\n  }\n} catch outer {\n  show error_code(outer)\n  show error_kind(outer)\n}\n",
    )
    .success()
    .stdout("CTX304\nIndexError\n");
}

#[test]
fn error_kind_separates_value_and_type_errors() {
    run_source(
        "try {\n  show \"a\" + 1\n} catch e {\n  show error_kind(e)\n}\ntry {\n  show 1 / 0\n} catch e {\n  show error_kind(e)\n}\n",
    )
    .success()
    .stdout("TypeError\nValueError\n");
}

#[test]
fn thrown_dict_keeps_code_kind_and_data() {
    run_source(
        "try {\n  throw {\"code\": \"CTX304\", \"message\": \"missing row\", \"data\": [4, 2]}\n} catch e {\n  show error_code(e)\n  show error_kind(e)\n  show error_data(e)\n}\n",
    )
    .success()
    .stdout("CTX304\nIndexError\n[4, 2]\n");
}

#[test]
fn finally_still_requires_catch_or_finally() {
    run_source("try {\n  show 1\n}\n")
        .failure()
        .stderr(predicate::str::contains("CTX002"));
}
