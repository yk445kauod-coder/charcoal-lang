use std::process::Command;

fn run_source(source: &str) -> (String, String, i32) {
    let dir = std::env::temp_dir().join(format!(
        "cortex-opt-{}-{}",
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
fn optimizer_snapshot_round_trips() {
    let (stdout, stderr, code) = run_source(
        "set layer to nn_linear(2, 2, 1)\nset params to nn_parameters(layer)\nset state to {\"m\": params, \"v\": params}\nset saved to nn_optimizer_to_lists(state)\nset restored to nn_optimizer_from_lists(saved)\nshow len(restored[\"m\"])\nshow saved == nn_optimizer_to_lists(restored)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "2\ntrue\n");
}

#[test]
fn optimizer_snapshot_rejects_a_malformed_entry() {
    let (_, stderr, code) = run_source("nn_optimizer_to_lists({\"m\": 5})\n");
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("CTX302"), "{stderr}");
    assert!(stderr.contains("optimizer state key m"), "{stderr}");
    assert!(stderr.contains("must be a list"), "{stderr}");
}

#[test]
fn optimizer_restore_rejects_a_malformed_entry() {
    let (_, stderr, code) = run_source("nn_optimizer_from_lists({\"v\": 5})\n");
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("CTX302"), "{stderr}");
    assert!(stderr.contains("optimizer state key v"), "{stderr}");
    assert!(stderr.contains("must be a list"), "{stderr}");
}
