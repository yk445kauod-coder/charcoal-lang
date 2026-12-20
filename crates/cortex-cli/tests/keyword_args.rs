use std::process::Command;

use tempfile::tempdir;

fn run(source: &str) -> std::process::Output {
    let dir = tempdir().unwrap();
    let script = dir.path().join("keywords.cortex");
    std::fs::write(&script, source).unwrap();
    Command::new(env!("CARGO_BIN_EXE_cortex"))
        .args(["run", script.to_str().unwrap()])
        .output()
        .unwrap()
}

#[test]
fn keyword_arguments_reach_functions_methods_and_natives() {
    let output = run(r#"func greet(name, greeting = "hello"):
  show greeting + " " + name
greet("A")
greet(name="B", greeting="hi")
greet("C", greeting="hey")
class Point:
  func init(x, y = 2):
    me.x = x
    me.y = y
  func total(extra = 0):
    return me.x + me.y + extra
p = Point(y=5, x=1)
show p.x
show p.y
show p.total(extra=4)
show round(number=3.14159, digits=2)
show join(items=["a", "b"], separator="-")
canvas_new(width=10, height=10)
show canvas_width()
"#);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "hello A
hi B
hey C
1
5
10
3.14
a-b
10
"
    );
}

#[test]
fn keyword_argument_errors_are_reported() {
    for (source, message) in [
        (
            "func f(a):\n  return a\nshow f(a=1, a=2)\n",
            "multiple values",
        ),
        ("show round(bogus=1)\n", "no parameter named 'bogus'"),
        ("show round(digits=2)\n", "missing argument 'number'"),
        (
            "show round(number=1, 2)\n",
            "positional argument follows a keyword argument",
        ),
    ] {
        let output = run(source);
        assert!(!output.status.success(), "{source}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(message),
            "{source}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
