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
fn plain_errors_have_no_cause_or_data() {
    run_source(
        "try {\n  show 1 / 0\n} catch e {\n  assert_eq(error_cause(e), null)\n  assert_eq(error_data(e), null)\n  show \"ok\"\n}\n",
    )
    .success()
    .stdout("ok\n");
}

#[test]
fn reraised_errors_have_no_cause_or_data() {
    run_source(
        "try {\n  try {\n    show 1 / 0\n  } catch e {\n    throw e\n  }\n} catch f {\n  assert_eq(error_cause(f), null)\n  assert_eq(error_data(f), null)\n  show \"ok\"\n}\n",
    )
    .success()
    .stdout("ok\n");
}

#[test]
fn raise_from_rejects_unknown_codes() {
    run_source(
        "try {\n  show 1 / 0\n} catch e {\n  throw {\"code\": \"CTX999\", \"message\": \"x\"} from e\n}\n",
    )
    .failure()
    .stderr(predicate::str::contains("CTX302"))
    .stderr(predicate::str::contains("CTX999"));
}

#[test]
fn raise_from_rejects_the_exit_sentinel() {
    run_source(
        "try {\n  show 1 / 0\n} catch e {\n  throw {\"code\": \"CTX000\", \"message\": \"0\"} from e\n}\n",
    )
    .failure()
    .stderr(predicate::str::contains("CTX302"));
}

#[test]
fn raise_from_keeps_code_kind_and_cause() {
    run_source(
        "try {\n  try {\n    show 1 / 0\n  } catch e {\n    throw {\"code\": \"CTX302\", \"message\": \"m\"} from e\n  }\n} catch f {\n  show error_code(f)\n  show error_kind(f)\n  show error_cause(f) == null\n}\n",
    )
    .success()
    .stdout("CTX302\nTypeError\nfalse\n");
}

#[test]
fn error_fields_are_strings() {
    run_source(
        "try {\n  throw {\"code\": 42, \"message\": [\"x\"]}\n} catch e {\n  show type(error_code(e))\n  show type(error_message(e))\n  show error_code(e)\n}\n",
    )
    .success()
    .stdout("str\nstr\n42\n");
}
