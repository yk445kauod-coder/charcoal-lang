use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn functional_ops_cover_activations_pooling_and_attention() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("functional.cortex");
    std::fs::write(
        &file,
        r#"show to_fixed(tensor_to_list(tensor_sigmoid(tensor([0])))[0], 4)
show to_fixed(tensor_to_list(tensor_tanh(tensor([0])))[0], 4)
show to_fixed(tensor_to_list(tensor_gelu(tensor([1])))[0], 4)
show to_fixed(tensor_to_list(tensor_silu(tensor([1])))[0], 4)
set img to tensor([[[1], [2], [3], [4]], [[5], [6], [7], [8]], [[9], [10], [11], [12]], [[13], [14], [15], [16]]], null, null, true)
show tensor_to_list(tensor_max_pool2d(img, 2, 2, 0))
show tensor_to_list(tensor_avg_pool2d(img, 2, 2, 0))
show tensor_to_list(tensor_grad(tensor_sum(tensor_max_pool2d(img, 2, 2, 0)), img))
show tensor_to_list(tensor_grad(tensor_sum(tensor_avg_pool2d(img, 2, 2, 0)), img))
show tensor_dropout(img, 0.5, false) == img
show tensor_shape(tensor_dropout(img, 0.5, true))
set x to tensor([[1, 2], [3, 4]], null, null, true)
set mask to tensor([[0, 1], [0, 0]])
set filled to tensor_masked_fill(x, mask, -1)
show tensor_to_list(filled)
show tensor_to_list(tensor_grad(tensor_sum(filled), x))
show tensor_to_list(tensor_one_hot(tensor([0, 2, 1], null, "i64"), 3))
set q to tensor([[1, 0], [0, 1]], null, null, true)
set attention to tensor_attention(q, q, q, null, true)
show to_fixed(tensor_get(attention, [0, 0]), 4)
show to_fixed(tensor_get(attention, [0, 1]), 4)
show to_fixed(tensor_get(attention, [1, 0]), 4)
show to_fixed(tensor_get(attention, [1, 1]), 4)
show tensor_shape(tensor_grad(tensor_sum(attention), q))
try {
  tensor_dropout(img, 1.5, true)
} catch e {
  show error_code(e)
}
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert().success().stdout(predicate::eq(
        "0.5000\n0.0000\n0.8412\n0.7311\n[[[6.0], [8.0]], [[14.0], [16.0]]]\n[[[3.5], [5.5]], [[11.5], [13.5]]]\n[[[0.0], [0.0], [0.0], [0.0]], [[0.0], [1.0], [0.0], [1.0]], [[0.0], [0.0], [0.0], [0.0]], [[0.0], [1.0], [0.0], [1.0]]]\n[[[0.25], [0.25], [0.25], [0.25]], [[0.25], [0.25], [0.25], [0.25]], [[0.25], [0.25], [0.25], [0.25]], [[0.25], [0.25], [0.25], [0.25]]]\ntrue\n[4, 4, 1]\n[[1.0, -1.0], [3.0, 4.0]]\n[[1.0, 0.0], [1.0, 1.0]]\n[[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]]\n1.0000\n0.0000\n0.3302\n0.6698\n[2, 2]\nCTX302\n",
    ));
}
