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
    // k-i-j order keeps the inner loop over contiguous `b` and `out` rows,
    // which lets LLVM vectorise the multiply-add and stays cache friendly.
    let mut out = vec![0.0; m * n];
    for inner in 0..k {
        let b_row = &b[inner * n..(inner + 1) * n];
        for row in 0..m {
            let a_value = a[row * k + inner];
            if a_value == 0.0 {
                continue;
            }
            let out_row = &mut out[row * n..(row + 1) * n];
            for column in 0..n {
                out_row[column] += a_value * b_row[column];
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(debug_assertions))]
    use std::time::Instant;

    #[test]
    fn matmul_matches_hand_computed_values() {
        let a = [1.0, 2.0, 3.0, 4.0];
        let b = [5.0, 6.0, 7.0, 8.0];
        assert_eq!(
            matmul(&a, &b, 2, 2, 2).unwrap(),
            vec![19.0, 22.0, 43.0, 50.0]
        );
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn matmul_512x512_is_fast_enough() {
        let size = 512;
        let a = vec![0.5f32; size * size];
        let b = vec![0.25f32; size * size];
        let started = Instant::now();
        let out = matmul(&a, &b, size, size, size).unwrap();
        let elapsed = started.elapsed();
        assert_eq!(out.len(), size * size);
        assert!(
            elapsed.as_millis() < 200,
            "512x512 matmul took {elapsed:?}, expected < 200 ms"
        );
    }
}
