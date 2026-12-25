use assert_cmd::Command;
use predicates::prelude::*;

/// Locks the contract of the single layer traversal in `nn/params.rs`: names,
/// flat parameters, writes and checkpoints must all agree on the same slots.
#[test]
fn one_traversal_backs_names_parameters_writes_and_checkpoints() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("nn_params.cortex");
    std::fs::write(
        &file,
        r#"set model to nn_sequential([nn_linear(2, 3, true, 1), nn_relu(), nn_layer_norm(3), nn_conv2d(1, 1, 3, 1, 1, 2), nn_attention(4, 3), nn_embedding(5, 3, 7)])
set params to nn_parameters(model)
set names to keys(nn_named_parameters(model))
set named_values to values(nn_named_parameters(model))
show len(names)
show len(params)
assert_eq(names, ["0.weight", "0.bias", "2.weight", "2.bias", "3.weight", "3.bias", "4.q_proj.weight", "4.q_proj.bias", "4.k_proj.weight", "4.k_proj.bias", "4.v_proj.weight", "4.v_proj.bias", "4.out_proj.weight", "4.out_proj.bias", "5.weight"])
for i in range(len(params)) {
  assert_eq(tensor_to_list(named_values[i]), tensor_to_list(params[i]))
}
set lists to nn_parameters_to_lists(model)
set restored to nn_parameters_from_lists(model, lists)
assert_eq(nn_parameters_to_lists(restored), lists)
set zero_grads to []
for p in params {
  push(zero_grads, p - p)
}
nn_apply_grad(model, zero_grads, 0.5)
assert_eq(nn_parameters_to_lists(model), lists)
show "ok"
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert().success().stdout(predicate::eq("15\n15\nok\n"));
}
