use std::time::Instant;

use cortex_runtime::run_source;

fn run(source: &str) -> String {
    run_source(source, "dict-semantics")
        .unwrap_or_else(|diagnostics| panic!("{diagnostics:?}"))
        .output
}

#[test]
fn keys_cover_scalar_kinds_and_numeric_aliases() {
    let output = run(r#"d = {1: "int", 1.0: "float", "a": 1, true: 2, null: 3}
show d[1]
show d[1.0]
show keys(d)
show values(d)
"#);
    assert_eq!(
        output,
        "float\nfloat\n[1, \"a\", true, null]\n[\"float\", 1, 2, 3]\n"
    );
}

#[test]
fn overwrite_keeps_the_original_position() {
    let output = run(r#"d = {"a": 1, "b": 2, "a": 3}
show keys(d)
show d["a"]
show len(d)
"#);
    assert_eq!(output, "[\"a\", \"b\"]\n3\n2\n");
}

#[test]
fn negative_zero_and_zero_are_the_same_key() {
    let output = run(r#"d = {0.0: "zero"}
d[float("-0")] = "negative"
show d[0.0]
show len(d)
"#);
    assert_eq!(output, "negative\n1\n");
}

#[test]
fn nan_keys_are_found_and_overwritten() {
    let output = run(r#"d = {float("nan"): "first"}
d[float("nan")] = "second"
show len(d)
show has_key(d, float("nan"))
show d[float("nan")]
show float("nan") == float("nan")
"#);
    assert_eq!(output, "1\ntrue\nsecond\nfalse\n");
}

#[test]
fn list_keys_use_structural_equality() {
    let output = run(r#"k = [1, 2]
d = {k: "list"}
show d[[1, 2]]
d[[3, 4]] = "other"
show keys(d)
"#);
    assert_eq!(output, "list\n[[1, 2], [3, 4]]\n");
}

#[test]
fn one_hundred_thousand_string_keys_insert_and_lookup() {
    let source = r#"d = {}
i = 0
while i < 100000 {
  d[str(i)] = i
  i = i + 1
}
i = 0
while i < 100000 {
  assert_eq(d[str(i)], i)
  i = i + 1
}
show "ok"
"#;
    let started = Instant::now();
    let output = run(source);
    let elapsed = started.elapsed();
    println!("100k string dict inserts + lookups: {elapsed:?}");
    assert_eq!(output, "ok\n");
    assert!(
        elapsed.as_secs() < 30,
        "100k dict operations took {elapsed:?}"
    );
}

#[test]
fn has_key_on_a_growing_dict_does_not_copy_the_dict() {
    let source = r#"d = {}
i = 0
while i < 20000 {
  d[str(i)] = i
  assert_eq(has_key(d, str(i)), true)
  i = i + 1
}
show "ok"
"#;
    let started = Instant::now();
    let output = run(source);
    let elapsed = started.elapsed();
    println!("20k insert + has_key: {elapsed:?}");
    assert_eq!(output, "ok\n");
    assert!(elapsed.as_secs() < 30, "has_key loop took {elapsed:?}");
}
