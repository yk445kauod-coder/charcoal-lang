use std::process::Command;

use tempfile::tempdir;

#[test]
fn serialize_round_trips_values_instances_and_cycles() {
    let dir = tempdir().unwrap();
    let script = dir.path().join("serial.cortex");
    std::fs::write(
        &script,
        r#"value = {"a": [1, 2], 3: "x", "s": set([1, 2])}
copy = deserialize(serialize(value))
show copy["a"][1]
show copy[3]
show len(copy["s"])
class P:
  func init x:
    me.x = x
p = P(5)
q = deserialize(serialize(p))
show q.x
a = [1]
push(a, a)
b = deserialize(serialize(a))
show len(b)
show b[1][0]
"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .args(["run", script.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "2\nx\n2\n5\n2\n1\n"
    );
}

#[test]
fn serialize_rejects_functions() {
    let dir = tempdir().unwrap();
    let script = dir.path().join("bad.cortex");
    std::fs::write(&script, "func f:\n  return 1\nshow serialize(f)\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .args(["run", script.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("cannot serialize a function"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn csv_parse_pads_ragged_rows() {
    let dir = tempdir().unwrap();
    let script = dir.path().join("csv.cortex");
    std::fs::write(
        &script,
        "set rows to csv_parse(\"a,b\\n1,2,3\\n4\\n\")\nshow rows\nset text to csv_stringify(rows)\nshow text\nshow csv_parse(text) == rows\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .args(["run", script.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "[[\"a\", \"b\", \"\"], [\"1\", \"2\", \"3\"], [\"4\", \"\", \"\"]]\na,b,\"\"\n1,2,3\n4,\"\",\"\"\ntrue\n"
    );
}
