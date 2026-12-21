use std::process::Command;

use tempfile::tempdir;

#[test]
fn canvas_image_ops_reject_huge_resize_and_blur() {
    let dir = tempdir().unwrap();
    let image = dir.path().join("one.png");
    let script = dir.path().join("limits.cortex");
    std::fs::write(
        &script,
        format!(
            r#"canvas_new(2, 2)
canvas_save("{image}")
set id to canvas_image_load("{image}")
try {{
  canvas_image_resize(id, 100000, 100000)
}} catch e {{
  show error_code(e)
}}
try {{
  canvas_image_blur(id, 1000000000.0)
}} catch e {{
  show error_code(e)
}}
show canvas_image_resize(id, 8, 8) >= 0
"#,
            image = image.display().to_string().replace('\\', "\\\\")
        ),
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
        "CTX314\nCTX314\ntrue\n"
    );
}
