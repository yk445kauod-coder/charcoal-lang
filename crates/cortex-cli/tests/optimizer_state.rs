use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn run_source(source: &str) -> (String, String, i32) {
    let dir = std::env::temp_dir().join(format!(
        "cortex-opt-state-{}-{}",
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
fn adamw_initialises_an_empty_state() {
    let (stdout, stderr, code) = run_source(
        "set layer to nn_linear(2, 2, 1)\n\
         set grads to nn_parameters(layer)\n\
         set state to {}\n\
         nn_apply_adamw(layer, grads, state, 1, 0.1)\n\
         show len(state[\"m\"])\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "2\n");
}

#[test]
fn adamw_rejects_state_from_another_model() {
    let (_, stderr, code) = run_source(
        "set layer to nn_linear(2, 2, 1)\n\
         set grads to nn_parameters(layer)\n\
         nn_apply_adamw(layer, grads, {\"m\": [], \"v\": []}, 1, 0.1)\n",
    );
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("CTX302"), "{stderr}");
    assert!(stderr.contains("optimizer state 'm'"), "{stderr}");
}

#[test]
fn momentum_rejects_state_from_another_model() {
    let (_, stderr, code) = run_source(
        "set layer to nn_linear(2, 2, 1)\n\
         set grads to nn_parameters(layer)\n\
         nn_apply_momentum(layer, grads, {\"buf\": []}, 0.1, 0.9)\n",
    );
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("CTX302"), "{stderr}");
    assert!(stderr.contains("optimizer state 'buf'"), "{stderr}");
}

#[test]
fn adamw_rejects_a_non_list_state_entry() {
    for bad in ["5", "null", "\"x\""] {
        let source = format!(
            "set layer to nn_linear(2, 2, 1)\n\
             set grads to nn_parameters(layer)\n\
             set state to {{\"m\": {bad}, \"v\": {bad}}}\n\
             nn_apply_adamw(layer, grads, state, 1, 0.1)\n\
             show \"unreachable\"\n"
        );
        let (stdout, stderr, code) = run_source(&source);
        assert_eq!(code, 1, "accepted {bad}: {stdout}");
        assert!(
            stderr.contains("CTX302") && stderr.contains("'m'"),
            "unexpected diagnostic for {bad}: {stderr}"
        );
    }
}

#[test]
fn momentum_rejects_a_non_list_state_entry() {
    for bad in ["5", "null", "\"x\""] {
        let source = format!(
            "set layer to nn_linear(2, 2, 1)\n\
             set grads to nn_parameters(layer)\n\
             set state to {{\"buf\": {bad}}}\n\
             nn_apply_momentum(layer, grads, state, 0.1, 0.9)\n\
             show \"unreachable\"\n"
        );
        let (stdout, stderr, code) = run_source(&source);
        assert_eq!(code, 1, "accepted {bad}: {stdout}");
        assert!(
            stderr.contains("CTX302") && stderr.contains("'buf'"),
            "unexpected diagnostic for {bad}: {stderr}"
        );
    }
}

#[test]
fn adamw_leaves_state_untouched_when_the_second_key_is_invalid() {
    let (stdout, stderr, code) = run_source(
        "set layer to nn_linear(2, 2, 1)\n\
         set grads to nn_parameters(layer)\n\
         set state to {\"v\": []}\n\
         try {\n\
           nn_apply_adamw(layer, grads, state, 1, 0.1)\n\
         } catch e {\n\
           show error_code(e)\n\
         }\n\
         show keys(state)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "CTX302\n[\"v\"]\n");
}

#[test]
fn adamw_leaves_empty_state_untouched_on_a_bad_gradient_shape() {
    let (stdout, stderr, code) = run_source(
        "set layer to nn_linear(2, 2, 1)\n\
         set params to nn_parameters(layer)\n\
         set grads to [tensor([1, 2, 3]), params[1] - params[1]]\n\
         set state to {}\n\
         try {\n\
           nn_apply_adamw(layer, grads, state, 1, 0.1)\n\
         } catch e {\n\
           show error_code(e)\n\
         }\n\
         show len(state)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "CTX302\n0\n");
}

#[test]
fn momentum_leaves_empty_state_untouched_on_a_bad_gradient_shape() {
    let (stdout, stderr, code) = run_source(
        "set layer to nn_linear(2, 2, 1)\n\
         set params to nn_parameters(layer)\n\
         set grads to [tensor([1, 2, 3]), params[1] - params[1]]\n\
         set state to {}\n\
         try {\n\
           nn_apply_momentum(layer, grads, state, 0.1, 0.9)\n\
         } catch e {\n\
           show error_code(e)\n\
         }\n\
         show len(state)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "CTX302\n0\n");
}
