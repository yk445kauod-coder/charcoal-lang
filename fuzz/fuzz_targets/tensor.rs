#![no_main]

use cortex_vm::{DType, Tensor};
use libfuzzer_sys::fuzz_target;

/// Builds a small (bounded) tensor from fuzz bytes so shape/dtype edge cases are
/// exercised without risking huge allocations.
fn build(data: &[u8]) -> Option<(Tensor, Vec<usize>)> {
    let rank = (data.first().copied()? as usize % 3) + 1;
    let mut shape = Vec::with_capacity(rank);
    let mut total = 1usize;
    let mut cursor = 1;
    for _ in 0..rank {
        let dim = (*data.get(cursor)? as usize % 8) + 1;
        cursor += 1;
        total = total.saturating_mul(dim);
        if total > 2048 {
            return None;
        }
        shape.push(dim);
    }
    let mut values = Vec::with_capacity(total);
    for i in 0..total {
        let byte = data.get(cursor + i).copied().unwrap_or(0);
        values.push(match byte % 7 {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => f64::NEG_INFINITY,
            3 => -0.0,
            _ => (byte as f64) / 16.0 - 4.0,
        });
    }
    let dtype = match data.get(cursor + total).copied().unwrap_or(0) % 4 {
        0 => DType::F64,
        1 => DType::F32,
        2 => DType::BF16,
        _ => DType::I64,
    };
    Tensor::new(values, shape.clone(), dtype)
        .ok()
        .map(|tensor| (tensor, shape))
}

fuzz_target!(|data: &[u8]| {
    let Some((tensor, shape)) = build(data) else {
        return;
    };
    let dims: Vec<isize> = shape.iter().map(|dim| *dim as isize).collect();
    let _ = tensor.reshape(&dims);
    let _ = tensor.transpose();
    let _ = tensor.softmax(shape.len().saturating_sub(1));
    let _ = tensor.sum(None);
    let _ = tensor.sum(Some(0));
    let _ = tensor.slice_axis(0, 0, shape[0] as isize);
    let _ = tensor.get(&vec![0isize; shape.len()]);
    let _ = tensor.gather_rows(&[0]);
    let _ = tensor.max_pool2d(2, 2, 0);

    if let Some((other, _)) = build(&data[data.len() / 2..]) {
        let _ = tensor.matmul(&other);
        let _ = tensor.broadcast_binary(&other, "add");
        let _ = tensor.broadcast_binary(&other, "mul");
    }
});
