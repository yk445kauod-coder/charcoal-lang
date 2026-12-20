use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn schedules_no_grad_and_clipping_work() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("training.cortex");
    std::fs::write(
        &file,
        r#"show lr_warmup_cosine(0, 100, 1.0, 10)
show lr_warmup_cosine(10, 100, 1.0, 10)
show lr_step(10, 1.0, 0.5, 5)
show lr_cosine(100, 100, 1.0, 0.0)
show grad_enabled()
set x to tensor([1, 2], null, null, true)
set y to no_grad(lambda: tensor_sum(x * 2))
show tensor_requires_grad(y)
show grad_enabled()
set grads to clip_grad_norm([tensor([3, 4])], 1.0)
show tensor_to_list(grads[0])
set clipped to clip_grad_value([tensor([-3, 4])], 1.0)
show tensor_to_list(clipped[0])
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert().success().stdout(predicate::eq(
        "0.0\n1.0\n0.25\n0.0\ntrue\nfalse\ntrue\n[0.6000000000000001, 0.8]\n[-1.0, 1.0]\n",
    ));
}
