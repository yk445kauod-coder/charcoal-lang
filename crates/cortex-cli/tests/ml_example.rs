use std::path::PathBuf;
use std::process::Command;

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("examples")
        .join(name)
}

#[test]
fn ml_tensor_xor_example_learns_xor() {
    let output = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .args(["run", example("ml_tensor_xor.cortex").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "example failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let data = stdout
        .split("data=[")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .unwrap_or_else(|| panic!("no tensor data in output: {stdout}"));
    let values: Vec<f64> = data
        .split(',')
        .map(|value| value.trim().parse().unwrap())
        .collect();
    assert_eq!(values.len(), 4, "{stdout}");
    for (value, expected) in values.iter().zip([0.0, 1.0, 1.0, 0.0]) {
        assert!(
            (value - expected).abs() < 0.1,
            "expected {expected}, got {value} in {stdout}"
        );
    }
}
