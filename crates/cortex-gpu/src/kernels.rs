//! CubeCL kernels shared by every supported GPU backend.
//!
//! The same kernel source is lowered to CUDA, HIP, Metal or WGSL by the
//! selected runtime, so there is one implementation to review and test.

use cubecl::prelude::*;

/// Element-wise `out = a + b`.
#[cube(launch)]
pub fn vector_add_kernel<F: Float>(a: &Array<F>, b: &Array<F>, out: &mut Array<F>) {
    let index = ABSOLUTE_POS;
    if index < out.len() {
        out[index] = a[index] + b[index];
    }
}

/// Dense matrix multiplication for row-major `[m, k] x [k, n]`.
#[cube(launch)]
pub fn matmul_kernel<F: Float>(
    a: &Array<F>,
    b: &Array<F>,
    out: &mut Array<F>,
    m: u32,
    k: u32,
    n: u32,
) {
    let row = CUBE_POS_X;
    let column = CUBE_POS_Y;
    if row < m && column < n {
        let mut sum = F::new(0.0_f32);
        for inner in 0..k {
            sum += a[row * k + inner] * b[inner * n + column];
        }
        out[row * n + column] = sum;
    }
}

/// Numerically stable row-wise softmax.
#[cube(launch)]
pub fn softmax_kernel<F: Float>(input: &Array<F>, out: &mut Array<F>, columns: u32) {
    let row = CUBE_POS_X;
    let offset = row * columns;
    let mut maximum = F::new(-3.4028235e38_f32);
    for column in 0..columns {
        let value = input[offset + column];
        if value > maximum {
            maximum = value;
        }
    }
    let mut total = F::new(0.0_f32);
    for column in 0..columns {
        total += F::exp(input[offset + column] - maximum);
    }
    for column in 0..columns {
        out[offset + column] = F::exp(input[offset + column] - maximum) / total;
    }
}

/// Row-wise layer normalization with an affine weight and bias.
#[cube(launch)]
pub fn layer_norm_kernel<F: Float>(
    input: &Array<F>,
    weight: &Array<F>,
    bias: &Array<F>,
    out: &mut Array<F>,
    columns: u32,
    count: F,
    epsilon: F,
) {
    let row = CUBE_POS_X;
    let offset = row * columns;
    let mut mean = F::new(0.0_f32);
    for column in 0..columns {
        mean += input[offset + column];
    }
    mean /= count;
    let mut variance = F::new(0.0_f32);
    for column in 0..columns {
        let delta = input[offset + column] - mean;
        variance += delta * delta;
    }
    variance /= count;
    let inverse = F::recip(F::sqrt(variance + epsilon));
    for column in 0..columns {
        let normalized = (input[offset + column] - mean) * inverse;
        out[offset + column] = normalized * weight[column] + bias[column];
    }
}

/// Row-wise RMS normalization with an affine weight.
#[cube(launch)]
pub fn rms_norm_kernel<F: Float>(
    input: &Array<F>,
    weight: &Array<F>,
    out: &mut Array<F>,
    columns: u32,
    count: F,
    epsilon: F,
) {
    let row = CUBE_POS_X;
    let offset = row * columns;
    let mut squares = F::new(0.0_f32);
    for column in 0..columns {
        let value = input[offset + column];
        squares += value * value;
    }
    let inverse = F::recip(F::sqrt(squares / count + epsilon));
    for column in 0..columns {
        out[offset + column] = input[offset + column] * inverse * weight[column];
    }
}
