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
            "--repetition-penalty",
            "1.2",
            "--no-repeat-ngram",
            "2",
            "Cortex",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).trim().is_empty());

    let script = dir.path().join("use_model.cortex");
    fs::write(
        &script,
        format!(
            "m = ai_load({:?})\nout = ai_generate(m, \"Cortex\", 2, 0.8)\nshow type(m)\nshow len(out) > 0\nshow len(ai_forward(m, [1, 2, 3])) > 0\n",
            model.to_str().unwrap()
        ),
    )
    .unwrap();
    let output = Command::cargo_bin("cortex")
        .unwrap()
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
        "ai_model\ntrue\ntrue\n"
    );
}

#[test]
fn ai_finetune_quantize_and_chat() {
    let dir = tempdir().unwrap();
    let corpus = dir.path().join("corpus.txt");
    let model = dir.path().join("model");
    let tuned = dir.path().join("tuned");
    let quantized = dir.path().join("quantized");
    let chat = dir.path().join("chat.jsonl");
    fs::write(
        &corpus,
        "Cortex trains small language models on the CPU. ".repeat(40),
    )
    .unwrap();
    fs::write(
        &chat,
        "{\"messages\":[{\"role\":\"user\",\"content\":\"What is Cortex?\"},{\"role\":\"assistant\",\"content\":\"A small language runtime.\"}]}\n",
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
            "1",
            "--batch",
            "1",
            "--seq-len",
            "4",
            "--lr",
            "0.001",
            "--validation-fraction",
            "0",
            "--json",
        ])
        .assert()
        .success();
    Command::cargo_bin("cortex")
        .unwrap()
        .args([
            "ai",
            "finetune",
            chat.to_str().unwrap(),
            "--model",
            model.to_str().unwrap(),
            "--out",
            tuned.to_str().unwrap(),
            "--format",
            "chat",
            "--steps",
            "1",
            "--batch",
            "1",
            "--seq-len",
            "4",
            "--validation-fraction",
            "0",
            "--lora-rank",
            "2",
            "--json",
        ])
        .assert()
        .success();
    let output = Command::cargo_bin("cortex")
        .unwrap()
        .args([
            "ai",
            "inspect",
            "--model",
            tuned.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["lora"]["rank"], 2);
    assert!(report["lora_parameters"].as_u64().unwrap() > 0);

    Command::cargo_bin("cortex")
        .unwrap()
        .args([
            "ai",
            "quantize",
            "--model",
            tuned.to_str().unwrap(),
            "--out",
            quantized.to_str().unwrap(),
            "--bits",
            "8",
            "--json",
        ])
        .assert()
        .success();
    let output = Command::cargo_bin("cortex")
        .unwrap()
        .args([
            "ai",
            "inspect",
            "--model",
            quantized.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["quantized_bits"], 8);

    let output = Command::cargo_bin("cortex")
        .unwrap()
        .args([
            "ai",
            "chat",
            "--model",
            quantized.to_str().unwrap(),
            "--max-new",
            "2",
            "--json",
        ])
        .write_stdin("What is Cortex?\n/exit\n")
        .output()
        .unwrap();
    assert!(output.status.success());
    let line = String::from_utf8_lossy(&output.stdout);
    let answer: serde_json::Value = serde_json::from_str(line.lines().next().unwrap()).unwrap();
    assert!(answer["answer"].as_str().is_some());
}
