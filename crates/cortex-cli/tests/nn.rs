use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn layers_compose_register_parameters_and_train() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("nn.cortex");
    std::fs::write(
        &file,
        r#"set model to nn_sequential([nn_linear(2, 8, true, 1), nn_relu(), nn_linear(8, 1, true, 2)])
set x to tensor([[0, 0], [0, 1], [1, 0], [1, 1]])
set y to tensor([[0], [1], [1], [0]])
set loss to tensor_sum((nn_forward(model, x) - y) * (nn_forward(model, x) - y))
show tensor_requires_grad(loss)
show len(nn_parameters(model))
set grads to []
for p in nn_parameters(model) {
  push(grads, tensor_grad(loss, p))
}
show len(grads)
set first to loss
nn_apply_grad(model, grads, 0.1)
set loss2 to tensor_sum((nn_forward(model, x) - y) * (nn_forward(model, x) - y))
show tensor_to_list(loss2) < tensor_to_list(first)
set emb to nn_embedding(5, 3, 7)
show tensor_shape(nn_forward(emb, [1, 3]))
show len(nn_parameters(emb))
set ln to nn_layer_norm(3)
show tensor_shape(nn_forward(ln, tensor([[1, 2, 3], [4, 5, 6]])))
set att to nn_attention(4, 3)
show tensor_shape(nn_forward(att, tensor([[1, 2, 3, 4], [2, 3, 4, 5]])))
show len(nn_parameters(att))
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert().success().stdout(predicate::eq(
        "true\n4\n4\ntrue\n[2, 3]\n1\n[2, 3]\n[2, 4]\n8\n",
    ));
}

#[test]
fn apply_grad_rejects_a_short_gradient_list() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("nn_error.cortex");
    std::fs::write(
        &file,
        r#"set layer to nn_linear(2, 3)
try {
  nn_apply_grad(layer, [], 0.1)
} catch e {
  show error_code(e)
}
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert().success().stdout(predicate::eq("CTX302\n"));
}
