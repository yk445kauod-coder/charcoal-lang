//! Runtime device selection for Cortex model execution.

use std::fmt;
use std::str::FromStr;

use candle_core::Device;
use serde::{Deserialize, Serialize};

use crate::{AiError, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accelerator {
    Auto,
    Cpu,
    Cuda,
    Metal,
    Rocm,
    WebGpu,
}

impl Accelerator {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Cpu => "cpu",
            Self::Cuda => "cuda",
            Self::Metal => "metal",
            Self::Rocm => "rocm",
            Self::WebGpu => "webgpu",
        }
    }
}

impl fmt::Display for Accelerator {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for Accelerator {
    type Err = String;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "cpu" => Ok(Self::Cpu),
            "cuda" | "nvidia" => Ok(Self::Cuda),
            "metal" | "apple" => Ok(Self::Metal),
            "rocm" | "hip" | "amd" => Ok(Self::Rocm),
            "webgpu" | "wgpu" => Ok(Self::WebGpu),
            other => Err(format!(
                "unknown accelerator '{other}'; expected auto, cpu, cuda, metal, rocm or webgpu"
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceSpec {
    pub accelerator: Accelerator,
    pub index: usize,
}

impl DeviceSpec {
    pub fn new(accelerator: Accelerator, index: usize) -> Self {
        Self { accelerator, index }
    }

    pub fn cpu() -> Self {
        Self::new(Accelerator::Cpu, 0)
    }

    pub fn from_env() -> Result<Self> {
        match std::env::var("CORTEX_DEVICE") {
            Ok(value) if !value.trim().is_empty() => value.parse().map_err(AiError::Invalid),
            _ => Ok(Self::cpu()),
        }
    }

    pub fn resolve(&self) -> Result<Device> {
        match self.accelerator {
            Accelerator::Auto => resolve_auto(),
            Accelerator::Cpu => Ok(Device::Cpu),
            Accelerator::Cuda => resolve_cuda(self.index),
            Accelerator::Metal => resolve_metal(self.index),
            Accelerator::Rocm => Err(AiError::Invalid(
                "ROCm is supported by the portable kernel backend (`cortex ai gpu --device rocm`) but Candle model execution is not wired to HIP yet".into(),
            )),
            Accelerator::WebGpu => Err(AiError::Invalid(
                "WebGPU is supported by the portable kernel backend (`cortex ai gpu --device webgpu`) but Candle model execution is not wired to WebGPU yet".into(),
            )),
        }
    }
}

impl Default for DeviceSpec {
    fn default() -> Self {
        Self::cpu()
    }
}

impl fmt::Display for DeviceSpec {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.accelerator, self.index)
    }
}

impl FromStr for DeviceSpec {
    type Err = String;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        let value = value.trim();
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

fn resolve_auto() -> Result<Device> {
    #[cfg(feature = "cuda")]
    if let Ok(device) = Device::new_cuda(0) {
        return Ok(device);
    }
    #[cfg(feature = "metal")]
    if let Ok(device) = Device::new_metal(0) {
        return Ok(device);
    }
    Ok(Device::Cpu)
}

#[cfg(feature = "cuda")]
fn resolve_cuda(index: usize) -> Result<Device> {
    Device::new_cuda(index).map_err(|error| {
        AiError::Invalid(format!(
            "CUDA device {index} is unavailable ({error}); rebuild with --features cuda and check the NVIDIA driver"
        ))
    })
}

#[cfg(not(feature = "cuda"))]
fn resolve_cuda(_index: usize) -> Result<Device> {
    Err(AiError::Invalid(
        "CUDA support is not compiled into this binary; rebuild with --features cuda".into(),
    ))
}

#[cfg(feature = "metal")]
fn resolve_metal(index: usize) -> Result<Device> {
    Device::new_metal(index).map_err(|error| {
        AiError::Invalid(format!(
            "Metal device {index} is unavailable ({error}); rebuild with --features metal on macOS"
        ))
    })
}

#[cfg(not(feature = "metal"))]
fn resolve_metal(_index: usize) -> Result<Device> {
    Err(AiError::Invalid(
        "Metal support is not compiled into this binary; rebuild with --features metal on macOS"
            .into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_device_specs() {
        assert_eq!(
            "cuda:2".parse::<DeviceSpec>().unwrap(),
            DeviceSpec::new(Accelerator::Cuda, 2)
        );
        assert_eq!(
            "metal".parse::<DeviceSpec>().unwrap(),
            DeviceSpec::new(Accelerator::Metal, 0)
        );
        assert!("bogus".parse::<DeviceSpec>().is_err());
    }

    #[test]
    fn cpu_resolves_without_gpu_features() {
        assert!(DeviceSpec::cpu().resolve().is_ok());
    }
}
