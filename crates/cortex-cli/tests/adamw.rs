use std::process::Command;

fn run_source(source: &str) -> (String, String, i32) {
    let dir = std::env::temp_dir().join(format!(
        "cortex-adamw-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("main.cortex");
    std::fs::write(&path, source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .arg("run")
        .arg(&path)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code().unwrap_or(-1),
    )
}

#[test]
fn adamw_rejects_negative_step() {
    let (_, stderr, code) = run_source("nn_apply_adamw(0, 0, {}, -1, 0.1)\n");
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("CTX302"), "{stderr}");
    assert!(stderr.contains("step must be positive"), "{stderr}");
}

#[test]
fn adamw_rejects_zero_step() {
    let (_, stderr, code) = run_source("nn_apply_adamw(0, 0, {}, 0, 0.1)\n");
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("CTX302"), "{stderr}");
    assert!(stderr.contains("step must be positive"), "{stderr}");
}
