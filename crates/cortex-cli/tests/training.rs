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
show grad_enabled()
set x to tensor([1, 2], null, null, true)
set y to no_grad(lambda: tensor_sum(x * 2))
show tensor_requires_grad(y)
show grad_enabled()
set grads to tensor_clip_grad_norm([tensor([3, 4])], 1.0)
show tensor_to_list(grads[0])
set clipped to tensor_clip_grad_value([tensor([-3, 4])], 1.0)
show tensor_to_list(clipped[0])
set loss to tensor_sum(x)
set scaled to loss_scale(loss, 4)
show tensor_to_list(scaled)
show tensor_to_list(loss_unscale([tensor([8, 16])], 4)[0])
show tensor_to_list(tensor_grad(scaled, x))
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert().success().stdout(predicate::eq(
        "0.0\n1.0\ntrue\nfalse\ntrue\n[0.6000000000000001, 0.8]\n[-1.0, 1.0]\n12.0\n[2.0, 4.0]\n[4.0, 4.0]\n",
    ));
}

#[test]
fn adamw_and_momentum_optimizers_match_flat_reference() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("optimizers.cortex");
    std::fs::write(
        &file,
        r#"set x to tensor([[1.0]])
set target to tensor([[2.0]])

set model to nn_linear(1, 1, true, 7)
set state to {}
set loss to tensor_sum((nn_forward(model, x) - target) * (nn_forward(model, x) - target))
set params to nn_parameters(model)
set grads to []
for p in params {
  push(grads, tensor_grad(loss, p))
}
set p0 to tensor_to_list(params[0])[0][0]
set g0 to tensor_to_list(grads[0])[0][0]
set ref1 to adam_update([p0], [g0], [0.0], [0.0], 1, 0.1)
nn_apply_adamw(model, grads, state, 1, 0.1)
set ours1 to tensor_to_list(nn_parameters(model)[0])[0][0]
show abs(ours1 - ref1[0][0]) < 0.000000001
show len(state["m"])
show len(state["v"])

set loss2 to tensor_sum((nn_forward(model, x) - target) * (nn_forward(model, x) - target))
set params2 to nn_parameters(model)
set grads2 to []
for p in params2 {
  push(grads2, tensor_grad(loss2, p))
}
set p1 to tensor_to_list(params2[0])[0][0]
set g1 to tensor_to_list(grads2[0])[0][0]
set m1 to tensor_to_list(state["m"][0])[0][0]
set v1 to tensor_to_list(state["v"][0])[0][0]
set ref2 to adam_update([p1], [g1], [m1], [v1], 2, 0.1)
nn_apply_adamw(model, grads2, state, 2, 0.1)
set ours2 to tensor_to_list(nn_parameters(model)[0])[0][0]
show abs(ours2 - ref2[0][0]) < 0.000000001

set model2 to nn_linear(1, 1, true, 9)
set state2 to {}
set loss3 to tensor_sum((nn_forward(model2, x) - target) * (nn_forward(model2, x) - target))
set params3 to nn_parameters(model2)
set grads3 to []
for p in params3 {
  push(grads3, tensor_grad(loss3, p))
}
set p2 to tensor_to_list(params3[0])[0][0]
set g2 to tensor_to_list(grads3[0])[0][0]
set ref3 to sgd_momentum_update([p2], [g2], [0.0], 0.1, 0.9)
nn_apply_momentum(model2, grads3, state2, 0.1, 0.9)
set ours3 to tensor_to_list(nn_parameters(model2)[0])[0][0]
show abs(ours3 - ref3[0][0]) < 0.000000001
show abs(tensor_to_list(state2["buf"][0])[0][0] - ref3[1][0]) < 0.000000001

set wd_model to nn_linear(1, 1, true, 3)
set before to tensor_to_list(nn_parameters(wd_model)[0])[0][0]
set wd_state to {}
nn_apply_adamw(wd_model, [tensor([0.0], [1, 1]), tensor([0.0])], wd_state, 1, 0.1, 0.9, 0.999, 0.00000001, 0.1)
set after to tensor_to_list(nn_parameters(wd_model)[0])[0][0]
show abs(after - before * 0.99) < 0.000000001

set opt_model to nn_linear(1, 1, true, 11)
set ostate to {}
set first_loss to tensor_sum((nn_forward(opt_model, x) - target) * (nn_forward(opt_model, x) - target))
for i from 0 to 19 {
  set step_loss to tensor_sum((nn_forward(opt_model, x) - target) * (nn_forward(opt_model, x) - target))
  set step_grads to []
  for p in nn_parameters(opt_model) {
    push(step_grads, tensor_grad(step_loss, p))
  }
  nn_apply_adamw(opt_model, step_grads, ostate, i + 1, 0.05)
}
set last_loss to tensor_sum((nn_forward(opt_model, x) - target) * (nn_forward(opt_model, x) - target))
show tensor_to_list(last_loss) < tensor_to_list(first_loss)

try { nn_apply_adamw(model, [], {}, 1, 0.1) } catch e { show error_code(e) }
try { nn_apply_adamw(model, grads, {}, 0, 0.1) } catch e { show error_code(e) }
try { nn_apply_momentum(model, grads, {}, 0.1, 2.0) } catch e { show error_code(e) }
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert().success().stdout(predicate::eq(
        "true\n2\n2\ntrue\ntrue\ntrue\ntrue\ntrue\nCTX302\nCTX302\nCTX302\n",
    ));
}

#[test]
fn checkpoint_round_trip_resumes_exactly() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("checkpoint.cortex");
    std::fs::write(
        &file,
        r#"set x to tensor([[1.0]])
set target to tensor([[3.0]])
set model to nn_linear(1, 1, true, 5)
set state to {}

for i from 0 to 2 {
  set loss to tensor_sum((nn_forward(model, x) - target) * (nn_forward(model, x) - target))
  set grads to []
  for p in nn_parameters(model) {
    push(grads, tensor_grad(loss, p))
  }
  nn_apply_adamw(model, grads, state, i + 1, 0.05)
}

set saved_params to nn_parameters_to_lists(model)
set saved_state to nn_optimizer_to_lists(state)

for i from 3 to 4 {
  set loss to tensor_sum((nn_forward(model, x) - target) * (nn_forward(model, x) - target))
  set grads to []
  for p in nn_parameters(model) {
    push(grads, tensor_grad(loss, p))
  }
  nn_apply_adamw(model, grads, state, i + 1, 0.05)
}
set expected to tensor_to_list(nn_parameters(model)[0])[0][0]

nn_parameters_from_lists(model, saved_params)
set state2 to nn_optimizer_from_lists(saved_state)

for i from 3 to 4 {
  set loss to tensor_sum((nn_forward(model, x) - target) * (nn_forward(model, x) - target))
  set grads to []
  for p in nn_parameters(model) {
    push(grads, tensor_grad(loss, p))
  }
  nn_apply_adamw(model, grads, state2, i + 1, 0.05)
}
set replayed to tensor_to_list(nn_parameters(model)[0])[0][0]

show abs(expected - replayed) < 0.000000000001
show len(saved_state["m"])
show len(saved_state["v"])
show len(saved_params)

try { nn_parameters_from_lists(model, [{"shape": [1], "dtype": "f64", "data": [0.0]}, {"shape": [1], "dtype": "f64", "data": [0.0]}]) } catch e { show error_code(e) }
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .success()
        .stdout(predicate::eq("true\n2\n2\n2\nCTX302\n"));
}

#[test]
fn named_parameters_follow_module_paths() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("named.cortex");
    std::fs::write(
        &file,
        r#"set model to nn_sequential([nn_linear(2, 3, true, 1), nn_relu(), nn_linear(3, 1, false, 2)])
set named to nn_named_parameters(model)
set flat to nn_parameters(model)
show str(len(named))
show str(len(flat))
show str(named["0.weight"] == flat[0])
show str(named["0.bias"] == flat[1])
show str(named["2.weight"] == flat[2])

set att to nn_attention(4, 7)
set an to nn_named_parameters(att)
show str(len(an))
show str(an["q_proj.weight"] == nn_parameters(att)[0])
show str(an["out_proj.bias"] == nn_parameters(att)[7])

try { nn_named_parameters(5) } catch e { show error_code(e) }
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert().success().stdout(predicate::eq(
        "3\n3\ntrue\ntrue\ntrue\n8\ntrue\ntrue\nCTX302\n",
    ));
}
