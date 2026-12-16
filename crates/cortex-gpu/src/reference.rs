//! CPU reference implementations used to validate every GPU backend.

/// Element-wise addition.
pub fn vector_add(a: &[f32], b: &[f32]) -> Result<Vec<f32>, String> {
    if a.len() != b.len() {
        return Err("vector_add operands have different lengths".into());
    }
    Ok(a.iter().zip(b).map(|(left, right)| left + right).collect())
}

/// Row-major `[m, k] x [k, n]` matrix multiplication.
pub fn matmul(a: &[f32], b: &[f32], m: usize, k: usize, n: usize) -> Result<Vec<f32>, String> {
    if a.len() != m * k || b.len() != k * n {
        return Err("matmul shape does not match the buffers".into());
    }
    let mut out = vec![0.0; m * n];
    for row in 0..m {
        for column in 0..n {
            let mut sum = 0.0;
            for inner in 0..k {
                sum += a[row * k + inner] * b[inner * n + column];
            }
            out[row * n + column] = sum;
        }
    }
    Ok(out)
}

/// Numerically stable row-wise softmax.
pub fn softmax(input: &[f32], rows: usize, columns: usize) -> Result<Vec<f32>, String> {
    if input.len() != rows * columns {
        return Err("softmax shape does not match the buffer".into());
    }
    let mut out = vec![0.0; input.len()];
    for row in 0..rows {
        let offset = row * columns;
        let maximum = input[offset..offset + columns]
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        let total: f32 = input[offset..offset + columns]
            .iter()
            .map(|value| (value - maximum).exp())
            .sum();
        for column in 0..columns {
            out[offset + column] = (input[offset + column] - maximum).exp() / total;
        }
    }
    Ok(out)
}

/// Row-wise layer normalization with affine weight and bias.
pub fn layer_norm(
    input: &[f32],
    weight: &[f32],
    bias: &[f32],
    rows: usize,
    columns: usize,
    epsilon: f32,
) -> Result<Vec<f32>, String> {
    if input.len() != rows * columns || weight.len() != columns || bias.len() != columns {
        return Err("layer_norm shape does not match the buffers".into());
    }
    let mut out = vec![0.0; input.len()];
    for row in 0..rows {
        let offset = row * columns;
        let mean = input[offset..offset + columns].iter().sum::<f32>() / columns as f32;
        let variance = input[offset..offset + columns]
            .iter()
            .map(|value| (value - mean) * (value - mean))
            .sum::<f32>()
            / columns as f32;
        let inverse = (variance + epsilon).sqrt().recip();
        for column in 0..columns {
            out[offset + column] =
                (input[offset + column] - mean) * inverse * weight[column] + bias[column];
        }
    }
    Ok(out)
}

/// Row-wise RMS normalization with affine weight.
pub fn rms_norm(
    input: &[f32],
    weight: &[f32],
    rows: usize,
    columns: usize,
    epsilon: f32,
) -> Result<Vec<f32>, String> {
    if input.len() != rows * columns || weight.len() != columns {
        return Err("rms_norm shape does not match the buffers".into());
    }
    let mut out = vec![0.0; input.len()];
    for row in 0..rows {
        let offset = row * columns;
        let mean_square = input[offset..offset + columns]
            .iter()
            .map(|value| value * value)
            .sum::<f32>()
            / columns as f32;
        let inverse = (mean_square + epsilon).sqrt().recip();
        for column in 0..columns {
            out[offset + column] = input[offset + column] * inverse * weight[column];
        }
    }
    Ok(out)
}

/// Sum of all values; a cheap device-independent result fingerprint.
pub fn checksum(values: &[f32]) -> f32 {
    values.iter().sum()
}
