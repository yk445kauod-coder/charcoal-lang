use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn tensors_build_broadcast_matmul_and_reduce() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("tensor.cortex");
    std::fs::write(
        &file,
        r#"set x to tensor([[1, 2], [3, 4]])
set y to tensor([[5, 6], [7, 8]])
show type(x)
show tensor_shape(x)
show tensor_ndim(x)
show tensor_dtype(x)
show tensor_to_list(x @ y)
show tensor_to_list(x + 1)
show tensor_to_list(x + tensor([10, 20]))
show tensor_to_list(tensor_reshape(x, [4]))
show tensor_to_list(tensor_transpose(x))
show tensor_to_list(tensor_sum(x, 0))
show tensor_to_list(x[0:1])
show tensor_to_list(x[-1:])
show tensor_to_list(tensor_relu(tensor([[-1, 2]])))
show x[0]
show x[[1, 0]]
show tensor_to_list(tensor([1, 2], null, "i64"))
show tensor_dtype(tensor([1, 2], null, "f32"))
show tensor_dtype(tensor([1.1], null, "bf16"))
show to_fixed(tensor_to_list(tensor([1.1], null, "bf16"))[0], 4)
show len(x)
for row in x {
  show len(row)
}
show x == x
show x == y
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert().success().stdout(
        "tensor\n[2, 2]\n2\nf64\n[[19.0, 22.0], [43.0, 50.0]]\n[[2.0, 3.0], [4.0, 5.0]]\n[[11.0, 22.0], [13.0, 24.0]]\n[1.0, 2.0, 3.0, 4.0]\n[[1.0, 3.0], [2.0, 4.0]]\n[4.0, 6.0]\n[[1.0, 2.0]]\n[[3.0, 4.0]]\n[[0.0, 2.0]]\ntensor(shape=[2], dtype=f64, data=[1.0, 2.0])\n3.0\n[1, 2]\nf32\nbf16\n1.1016\n2\n2\n2\ntrue\nfalse\n",
    );
}

#[test]
fn tensor_shape_errors_raise_ctx302() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("errors.cortex");
    std::fs::write(
        &file,
        r#"set x to tensor([[1, 2], [3, 4]])
try {
  tensor([[1, 2], [3]])
} catch e {
  show error_code(e)
}
try {
  x @ tensor([1, 2, 3])
} catch e {
  show error_code(e)
}
try {
  tensor_reshape(x, [3])
} catch e {
  show error_code(e)
}
try {
  x + tensor([1, 2, 3])
} catch e {
  show error_code(e)
}
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .success()
        .stdout(predicate::eq("CTX302\nCTX302\nCTX302\nCTX302\n"));
}

#[test]
fn autograd_returns_gradients_for_tensor_graphs() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("grad.cortex");
    std::fs::write(
        &file,
        r#"set x to tensor([[1, 2, 3]], null, null, true)
set w to tensor([1, 0, -1, 2, 1, 0], [3, 2], null, true)
set loss to tensor_sum(x @ w)
show tensor_requires_grad(loss)
show tensor_requires_grad(x)
show tensor_to_list(tensor_grad(loss, w))
show tensor_to_list(tensor_grad(loss, x))
set y to tensor([[-1, 2]], null, null, true)
set b to tensor([1, 1], null, null, true)
set l2 to tensor_sum(tensor_relu(y + b))
show tensor_to_list(tensor_grad(l2, b))
show tensor_to_list(tensor_grad(l2, y))
show tensor_requires_grad(tensor_detach(loss))
try {
  tensor_grad(tensor([1, 2]), tensor([1, 2]))
} catch e {
  show error_code(e)
}
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert().success().stdout(predicate::eq(
        "true\ntrue\n[[1.0, 1.0], [2.0, 2.0], [3.0, 3.0]]\n[[1.0, 1.0, 1.0]]\n[0.0, 1.0]\n[[0.0, 1.0]]\nfalse\nCTX302\n",
    ));
}

#[test]
fn astype_converts_dtype_and_rejects_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("astype.cortex");
    std::fs::write(
        &file,
        r#"show tensor_dtype(tensor_astype(tensor([1.5]), "f32"))
show tensor_dtype(tensor_astype(tensor([1.5]), "bf16"))
show tensor_to_list(tensor_astype(tensor([1.7]), "i64"))
show tensor_to_list(tensor_astype(tensor([1]), "f64"))
try { tensor_astype(tensor([1.0]), "nope") } catch e { show error_code(e) }
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .success()
        .stdout(predicate::eq("f32\nbf16\n[1]\n[1.0]\nCTX302\n"));
}
