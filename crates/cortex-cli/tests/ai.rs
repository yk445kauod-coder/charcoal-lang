use std::fs;

use assert_cmd::Command;
use tempfile::tempdir;

#[test]
fn ai_train_inspect_and_generate() {
    let dir = tempdir().unwrap();
    let corpus = dir.path().join("corpus.txt");
    let model = dir.path().join("model");
    fs::write(
        &corpus,
        "Cortex trains small language models on the CPU. ".repeat(40),
    )
    .unwrap();

    Command::cargo_bin("cortex")
        .unwrap()
        .args([
            "ai",
            "train",
            corpus.to_str().unwrap(),
            "--out",
            model.to_str().unwrap(),
            "--vocab",
            "300",
            "--hidden",
            "16",
            "--layers",
            "1",
            "--heads",
            "2",
            "--max-seq",
            "8",
            "--ffn",
            "32",
            "--steps",
            "2",
            "--batch",
            "1",
            "--seq-len",
            "4",
            "--lr",
            "0.001",
            "--json",
        ])
        .assert()
        .success();

    Command::cargo_bin("cortex")
        .unwrap()
        .args([
            "ai",
            "train",
            corpus.to_str().unwrap(),
            "--out",
            model.to_str().unwrap(),
            "--steps",
            "1",
            "--batch",
            "1",
            "--seq-len",
            "4",
            "--lr",
            "0.001",
            "--resume",
            "--json",
        ])
        .assert()
        .success();

    let output = Command::cargo_bin("cortex")
        .unwrap()
        .args([
            "ai",
            "eval",
            "--model",
            model.to_str().unwrap(),
            corpus.to_str().unwrap(),
            "--batch",
            "1",
            "--seq-len",
            "4",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["loss"].as_f64().unwrap().is_finite());
    assert!(report["perplexity"].as_f64().unwrap() > 1.0);

    let output = Command::cargo_bin("cortex")
        .unwrap()
        .args([
            "ai",
            "inspect",
            "--model",
            model.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["parameters"].as_u64().unwrap() > 0);
    assert!(report["vocab_size"].as_u64().unwrap() > 0);

    let output = Command::cargo_bin("cortex")
        .unwrap()
        .args([
            "ai",
            "generate",
            "--model",
            model.to_str().unwrap(),
            "--max-new",
            "2",
            "Cortex",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).trim().is_empty());
}
