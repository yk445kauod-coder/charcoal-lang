//! Checkpoint loading shared by the Hugging Face adapters.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use candle_core::{DType, Device};
use candle_nn::VarBuilder;

use crate::{AiError, MODEL_FILE, Result, safe_relative_path};

const SAFETENSORS_INDEX: &str = "model.safetensors.index.json";
const PYTORCH_WEIGHTS: &str = "pytorch_model.bin";

/// Load a Hugging Face checkpoint from a single safetensors file, a sharded
/// safetensors index, or a PyTorch `.bin` file.
pub fn load_var_builder(dir: &Path) -> Result<VarBuilder<'static>> {
    load_var_builder_on(dir, &Device::Cpu)
}

/// Load a Hugging Face checkpoint onto an explicit device.
pub fn load_var_builder_on(dir: &Path, device: &Device) -> Result<VarBuilder<'static>> {
    let single = dir.join(MODEL_FILE);
    if single.exists() {
        // SAFETY: the checkpoint is a local file supplied by the caller. The
        // adapter does not mutate it while the mapping is alive.
        return Ok(unsafe { VarBuilder::from_mmaped_safetensors(&[single], DType::F32, device)? });
    }
    let index = dir.join(SAFETENSORS_INDEX);
    if index.exists() {
        let value: serde_json::Value = serde_json::from_str(&fs::read_to_string(&index)?)?;
        let weight_map = value
            .get("weight_map")
            .and_then(serde_json::Value::as_object)
            .ok_or_else(|| AiError::Invalid(format!("{} has no weight_map", index.display())))?;
        let mut names = BTreeSet::new();
        for file in weight_map.values() {
            let file = file.as_str().ok_or_else(|| {
                AiError::Invalid(format!("{} has a non-string shard name", index.display()))
            })?;
            if safe_relative_path(file).is_none() {
                return Err(AiError::Invalid(format!(
                    "{} references unsafe shard '{file}'",
                    index.display()
                )));
            }
            names.insert(file.to_string());
        }
        if names.is_empty() {
            return Err(AiError::Invalid(format!(
                "{} has an empty weight_map",
                index.display()
            )));
        }
        let paths: Vec<_> = names.iter().map(|name| dir.join(name)).collect();
        for path in &paths {
            if !path.exists() {
                return Err(AiError::Invalid(format!(
                    "missing safetensors shard {}",
                    path.display()
                )));
            }
        }
        // SAFETY: the shards are local files supplied by the caller. The
        // adapter does not mutate them while the mapping is alive.
        return Ok(unsafe { VarBuilder::from_mmaped_safetensors(&paths, DType::F32, device)? });
    }
    let pytorch = dir.join(PYTORCH_WEIGHTS);
    if pytorch.exists() {
        return Ok(VarBuilder::from_pth(pytorch, DType::F32, device)?);
    }
    Err(AiError::Invalid(format!(
        "{} has no model.safetensors, model.safetensors.index.json or pytorch_model.bin",
        dir.display()
    )))
}
