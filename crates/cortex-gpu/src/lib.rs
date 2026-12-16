//! Portable GPU compute kernels for Cortex.
//!
//! Kernels are written once in CubeCL and lowered to CUDA, HIP, Metal or WGSL
//! by the selected runtime. The CPU reference implementation is always
//! available and is used to validate GPU results.

use std::fmt;
use std::str::FromStr;
use std::time::Instant;

#[cfg(any(
    feature = "cuda",
    feature = "metal",
    feature = "rocm",
    feature = "webgpu"
))]
use cubecl::prelude::*;
use serde::Serialize;

#[cfg(any(
    feature = "cuda",
    feature = "metal",
    feature = "rocm",
    feature = "webgpu"
))]
pub mod kernels;
pub mod reference;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Cpu,
    Cuda,
    Metal,
    Rocm,
    WebGpu,
}

impl Backend {
    pub const ALL: [Backend; 5] = [
        Backend::Cpu,
        Backend::Cuda,
        Backend::Metal,
        Backend::Rocm,
        Backend::WebGpu,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Cuda => "cuda",
            Self::Metal => "metal",
            Self::Rocm => "rocm",
            Self::WebGpu => "webgpu",
        }
    }

    pub fn is_compiled(self) -> bool {
        match self {
            Self::Cpu => true,
            Self::Cuda => cfg!(feature = "cuda"),
            Self::Metal => cfg!(feature = "metal"),
            Self::Rocm => cfg!(feature = "rocm") && cfg!(target_os = "linux"),
            Self::WebGpu => cfg!(feature = "webgpu"),
        }
    }
}

impl fmt::Display for Backend {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for Backend {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "cpu" => Ok(Self::Cpu),
            "cuda" | "nvidia" => Ok(Self::Cuda),
            "metal" | "apple" => Ok(Self::Metal),
            "rocm" | "hip" | "amd" => Ok(Self::Rocm),
            "webgpu" | "wgpu" => Ok(Self::WebGpu),
            other => Err(format!(
                "unknown GPU backend '{other}'; expected cpu, cuda, metal, rocm or webgpu"
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Device {
    pub backend: Backend,
    pub index: usize,
}

impl Device {
    pub fn new(backend: Backend, index: usize) -> Self {
        Self { backend, index }
    }

    pub fn cpu() -> Self {
        Self::new(Backend::Cpu, 0)
    }
}

impl Default for Device {
    fn default() -> Self {
        Self::cpu()
    }
}

impl fmt::Display for Device {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.backend, self.index)
    }
}

impl FromStr for Device {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let value = value.trim();
        if value.eq_ignore_ascii_case("auto") {
            for backend in [
                Backend::Cuda,
                Backend::Metal,
                Backend::Rocm,
                Backend::WebGpu,
            ] {
                if backend.is_compiled() {
                    return Ok(Self::new(backend, 0));
                }
            }
            return Ok(Self::cpu());
        }
        let (name, index) = match value.split_once(':') {
            Some((name, index)) => (
                name,
                index
                    .parse::<usize>()
                    .map_err(|_| format!("invalid device index in '{value}'"))?,
            ),
            None => (value, 0),
        };
        Ok(Self::new(name.parse()?, index))
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct KernelReport {
    pub backend: String,
    pub device_index: usize,
    pub size: usize,
    pub vector_add: f32,
    pub matmul: f32,
    pub softmax: f32,
    pub layer_norm: f32,
    pub rms_norm: f32,
    pub elapsed_ms: u64,
    pub compiled_backends: Vec<String>,
}

pub fn compiled_backends() -> Vec<String> {
    Backend::ALL
        .iter()
        .filter(|backend| backend.is_compiled())
        .map(|backend| backend.as_str().to_string())
        .collect()
}

fn not_compiled(backend: Backend) -> String {
    format!(
        "the {backend} backend is not compiled into this binary; rebuild with --features {}",
        match backend {
            Backend::Cuda => "gpu-cuda",
            Backend::Metal => "gpu-metal",
            Backend::Rocm => "gpu-rocm",
            Backend::WebGpu => "gpu-webgpu",
            Backend::Cpu => "gpu",
        }
    )
}

fn inputs(size: usize) -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>) {
    let left: Vec<f32> = (0..size * size)
        .map(|index| ((index % 19) as f32 - 9.0) * 0.03125)
        .collect();
    let right: Vec<f32> = (0..size * size)
        .map(|index| ((index % 13) as f32 - 6.0) * 0.0625)
        .collect();
    let weight: Vec<f32> = (0..size)
        .map(|index| 0.5 + (index % 7) as f32 * 0.125)
        .collect();
    let bias: Vec<f32> = (0..size)
        .map(|index| (index % 5) as f32 * 0.03125 - 0.0625)
        .collect();
    (left, right, weight, bias)
}

fn cpu_results(size: usize) -> Result<[f32; 5], String> {
    let (left, right, weight, bias) = inputs(size);
    let vector_add = reference::checksum(&reference::vector_add(&left[..size], &right[..size])?);
    let matmul = reference::checksum(&reference::matmul(&left, &right, size, size, size)?);
    let softmax = reference::checksum(&reference::softmax(&left, size, size)?);
    let layer_norm = reference::checksum(&reference::layer_norm(
        &left, &weight, &bias, size, size, 1e-5,
    )?);
    let rms_norm = reference::checksum(&reference::rms_norm(&left, &weight, size, size, 1e-5)?);
    Ok([vector_add, matmul, softmax, layer_norm, rms_norm])
}

/// Run every kernel on `device` and return checksums plus wall-clock time.
pub fn run(device: &Device, size: usize) -> Result<KernelReport, String> {
    if size == 0 || size > 512 {
        return Err("kernel size must be in 1..=512".into());
    }
    let started = Instant::now();
    let backend = device.backend;
    let [vector_add, matmul, softmax, layer_norm, rms_norm] = match backend {
        Backend::Cpu => cpu_results(size)?,
        Backend::Cuda => guard(backend, || run_cuda(device.index, size))?,
        Backend::Metal => guard(backend, || run_metal(device.index, size))?,
        Backend::Rocm => guard(backend, || run_rocm(device.index, size))?,
        Backend::WebGpu => guard(backend, || run_webgpu(device.index, size))?,
    };
    Ok(KernelReport {
        backend: device.backend.as_str().into(),
        device_index: device.index,
        size,
        vector_add,
        matmul,
        softmax,
        layer_norm,
        rms_norm,
        elapsed_ms: started.elapsed().as_millis() as u64,
        compiled_backends: compiled_backends(),
    })
}

fn guard<F>(backend: Backend, run: F) -> Result<[f32; 5], String>
where
    F: FnOnce() -> Result<[f32; 5], String>,
{
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(result) => result,
        Err(payload) => {
            let message = payload
                .downcast_ref::<&str>()
                .map(|value| (*value).to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown runtime panic".into());
            Err(format!(
                "{backend} backend failed to initialize: {message}; install the driver or use --device cpu"
            ))
        }
    }
}

#[cfg(feature = "cuda")]
fn run_cuda(index: usize, size: usize) -> Result<[f32; 5], String> {
    let device = cubecl::cuda::CudaDevice::new(index);
    let client = cubecl::cuda::CudaRuntime::client(&device);
    run_client::<cubecl::cuda::CudaRuntime>(&client, size)
}

#[cfg(not(feature = "cuda"))]
fn run_cuda(_index: usize, _size: usize) -> Result<[f32; 5], String> {
    Err(not_compiled(Backend::Cuda))
}

#[cfg(all(feature = "rocm", target_os = "linux"))]
fn run_rocm(index: usize, size: usize) -> Result<[f32; 5], String> {
    let device = cubecl::hip::HipDevice::new(index);
    let client = cubecl::hip::HipRuntime::client(&device);
    run_client::<cubecl::hip::HipRuntime>(&client, size)
}

#[cfg(not(all(feature = "rocm", target_os = "linux")))]
fn run_rocm(_index: usize, _size: usize) -> Result<[f32; 5], String> {
    Err(not_compiled(Backend::Rocm))
}

#[cfg(feature = "metal")]
fn run_metal(index: usize, size: usize) -> Result<[f32; 5], String> {
    run_wgpu::<cubecl::wgpu::Metal>(index, size)
}

#[cfg(not(feature = "metal"))]
fn run_metal(_index: usize, _size: usize) -> Result<[f32; 5], String> {
    Err(not_compiled(Backend::Metal))
}

#[cfg(feature = "webgpu")]
fn run_webgpu(index: usize, size: usize) -> Result<[f32; 5], String> {
    run_wgpu::<cubecl::wgpu::WebGpu>(index, size)
}

#[cfg(not(feature = "webgpu"))]
fn run_webgpu(_index: usize, _size: usize) -> Result<[f32; 5], String> {
    Err(not_compiled(Backend::WebGpu))
}

#[cfg(any(feature = "metal", feature = "webgpu"))]
fn run_wgpu<G: cubecl::wgpu::GraphicsApi>(index: usize, size: usize) -> Result<[f32; 5], String> {
    let device = if index == 0 {
        cubecl::wgpu::WgpuDevice::DefaultDevice
    } else {
        cubecl::wgpu::WgpuDevice::DiscreteGpu(index)
    };
    #[cfg(not(target_family = "wasm"))]
    let _setup = cubecl::wgpu::init_setup::<G>(&device, Default::default());
    let client = cubecl::wgpu::WgpuRuntime::client(&device);
    run_client::<cubecl::wgpu::WgpuRuntime>(&client, size)
}

#[cfg(any(
    feature = "cuda",
    feature = "metal",
    feature = "rocm",
    feature = "webgpu"
))]
fn run_client<R: Runtime>(
    client: &ComputeClient<R::Server, R::Channel>,
    size: usize,
) -> Result<[f32; 5], String> {
    let (left, right, weight, bias) = inputs(size);
    let left_handle = client.create(f32::as_bytes(&left));
    let right_handle = client.create(f32::as_bytes(&right));
    let weight_handle = client.create(f32::as_bytes(&weight));
    let bias_handle = client.create(f32::as_bytes(&bias));

    let add_handle = client.empty(size * core::mem::size_of::<f32>());
    let cubes = (size as u32).div_ceil(256);
    unsafe {
        kernels::vector_add_kernel::launch::<f32, R>(
            client,
            CubeCount::Static(cubes, 1, 1),
            CubeDim::new(256, 1, 1),
            ArrayArg::from_raw_parts::<f32>(&left_handle, size, 1),
            ArrayArg::from_raw_parts::<f32>(&right_handle, size, 1),
            ArrayArg::from_raw_parts::<f32>(&add_handle, size, 1),
        );
    }
    let vector_add = checksum::<R>(client, &add_handle, size);

    let matmul_handle = client.empty(size * size * core::mem::size_of::<f32>());
    unsafe {
        kernels::matmul_kernel::launch::<f32, R>(
            client,
            CubeCount::Static(size as u32, size as u32, 1),
            CubeDim::new(1, 1, 1),
            ArrayArg::from_raw_parts::<f32>(&left_handle, size * size, 1),
            ArrayArg::from_raw_parts::<f32>(&right_handle, size * size, 1),
            ArrayArg::from_raw_parts::<f32>(&matmul_handle, size * size, 1),
            ScalarArg::new(size as u32),
            ScalarArg::new(size as u32),
            ScalarArg::new(size as u32),
        );
    }
    let matmul = checksum::<R>(client, &matmul_handle, size * size);

    let softmax_handle = client.empty(size * size * core::mem::size_of::<f32>());
    unsafe {
        kernels::softmax_kernel::launch::<f32, R>(
            client,
            CubeCount::Static(size as u32, 1, 1),
            CubeDim::new(1, 1, 1),
            ArrayArg::from_raw_parts::<f32>(&left_handle, size * size, 1),
            ArrayArg::from_raw_parts::<f32>(&softmax_handle, size * size, 1),
            ScalarArg::new(size as u32),
        );
    }
    let softmax = checksum::<R>(client, &softmax_handle, size * size);

    let layer_handle = client.empty(size * size * core::mem::size_of::<f32>());
    unsafe {
        kernels::layer_norm_kernel::launch::<f32, R>(
            client,
            CubeCount::Static(size as u32, 1, 1),
            CubeDim::new(1, 1, 1),
            ArrayArg::from_raw_parts::<f32>(&left_handle, size * size, 1),
            ArrayArg::from_raw_parts::<f32>(&weight_handle, size, 1),
            ArrayArg::from_raw_parts::<f32>(&bias_handle, size, 1),
            ArrayArg::from_raw_parts::<f32>(&layer_handle, size * size, 1),
            ScalarArg::new(size as u32),
            ScalarArg::new(size as f32),
            ScalarArg::new(1e-5f32),
        );
    }
    let layer_norm = checksum::<R>(client, &layer_handle, size * size);

    let rms_handle = client.empty(size * size * core::mem::size_of::<f32>());
    unsafe {
        kernels::rms_norm_kernel::launch::<f32, R>(
            client,
            CubeCount::Static(size as u32, 1, 1),
            CubeDim::new(1, 1, 1),
            ArrayArg::from_raw_parts::<f32>(&left_handle, size * size, 1),
            ArrayArg::from_raw_parts::<f32>(&weight_handle, size, 1),
            ArrayArg::from_raw_parts::<f32>(&rms_handle, size * size, 1),
            ScalarArg::new(size as u32),
            ScalarArg::new(size as f32),
            ScalarArg::new(1e-5f32),
        );
    }
    let rms_norm = checksum::<R>(client, &rms_handle, size * size);

    Ok([vector_add, matmul, softmax, layer_norm, rms_norm])
}

#[cfg(any(
    feature = "cuda",
    feature = "metal",
    feature = "rocm",
    feature = "webgpu"
))]
fn checksum<R: Runtime>(
    client: &ComputeClient<R::Server, R::Channel>,
    handle: &cubecl::server::Handle,
    length: usize,
) -> f32 {
    let bytes = client.read_one(handle.clone().binding());
    let values = f32::from_bytes(&bytes);
    debug_assert_eq!(values.len(), length);
    values.iter().sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_devices() {
        assert_eq!("cpu".parse::<Device>().unwrap(), Device::cpu());
        assert_eq!(
            "cuda:2".parse::<Device>().unwrap(),
            Device::new(Backend::Cuda, 2)
        );
        assert_eq!(
            "hip".parse::<Device>().unwrap(),
            Device::new(Backend::Rocm, 0)
        );
        assert!("not-a-gpu".parse::<Device>().is_err());
    }

    #[test]
    fn cpu_kernels_match_reference_checksums() {
        let report = run(&Device::cpu(), 16).unwrap();
        let expected = cpu_results(16).unwrap();
        assert_eq!(report.vector_add, expected[0]);
        assert_eq!(report.matmul, expected[1]);
        assert_eq!(report.softmax, expected[2]);
        assert_eq!(report.layer_norm, expected[3]);
        assert_eq!(report.rms_norm, expected[4]);
        assert!(report.compiled_backends.contains(&"cpu".to_string()));
    }

    #[test]
    fn rejects_bad_sizes_and_uncompiled_backends() {
        assert!(run(&Device::cpu(), 0).is_err());
        assert!(run(&Device::cpu(), 513).is_err());
        if !cfg!(feature = "cuda") {
            assert!(run(&Device::new(Backend::Cuda, 0), 8).is_err());
        }
    }

    #[test]
    fn softmax_rows_sum_to_one() {
        let values = reference::softmax(&[1.0, 2.0, 3.0, -1.0, 0.0, 1.0], 2, 3).unwrap();
        for row in values.chunks(3) {
            let sum: f32 = row.iter().sum();
            assert!((sum - 1.0).abs() < 1e-6);
        }
    }
}
