use std::process::Command;

use tempfile::tempdir;

#[test]
fn matrix_shape_overflow_returns_validation_errors() {
    let dir = tempdir().unwrap();
    let script = dir.path().join("limits.cortex");
    std::fs::write(
        &script,
        r#"try {
  transpose([1.0], 9223372036854775807, 3)
} catch e {
  show error_code(e)
  show error_message(e)
}
try {
  matmul_f64([1.0], [1.0], 9223372036854775807, 3, 1)
} catch e {
  show error_code(e)
  show error_message(e)
}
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
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("CTX302"), "{stdout}");
    assert!(
        stdout.contains("transpose dimensions are too large"),
        "{stdout}"
    );
    assert!(
        stdout.contains("matmul_f64 dimensions are too large"),
        "{stdout}"
    );
    assert!(!stdout.contains("CTX399"), "{stdout}");
}
