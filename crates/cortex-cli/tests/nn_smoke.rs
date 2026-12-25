use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn run_source(source: &str) -> (String, String, i32) {
    let dir = std::env::temp_dir().join(format!(
        "cortex-nn-smoke-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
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
fn conv2d_forward_keeps_the_expected_output_size() {
    let (stdout, stderr, code) = run_source(
        "set image to tensor([1.0, 2.0, 3.0, 4.0], [2, 2, 1])\n\
         set weight to tensor([1.0], [1, 1, 1, 1])\n\
         show len(tensor_to_list(tensor_conv2d(image, weight)))\n\
         set big to tensor([0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0], [4, 4, 1])\n\
         set conv to nn_conv2d(1, 2, 3, 1, 0, 1)\n\
         show len(tensor_to_list(nn_forward(conv, big)))\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "2\n2\n");
}

#[test]
fn embedding_and_layer_norm_forward() {
    let (stdout, stderr, code) = run_source(
        "set emb to nn_embedding(10, 4, 1)\n\
         show len(tensor_to_list(nn_forward(emb, [1, 2])))\n\
         set norm to nn_layer_norm(4)\n\
         show len(tensor_to_list(nn_forward(norm, tensor([1.0, 2.0, 3.0, 4.0], [4]))))\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "2\n4\n");
}

#[test]
fn train_and_eval_toggle_the_layer_flag() {
    let (stdout, stderr, code) = run_source(
        "set layer to nn_linear(2, 2, 1)\n\
         nn_train(layer)\n\
         nn_eval(layer)\n\
         show \"ok\"\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "ok\n");
}
