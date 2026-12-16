//! Weight-only post-training quantization for Cortex checkpoints.

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;

use candle_core::{Device, Tensor};
use serde::Serialize;

use crate::{
    AiError, CONFIG_FILE, CortexModel, LORA_FILE, LORA_WEIGHTS_FILE, Result, TOKENIZER_FILE,
};

const MAGIC: &[u8; 8] = b"CTXQNT01";
const VERSION: u32 = 1;
const QUANT_CONFIG: &str = "quantization.json";

#[derive(Clone, Debug, Serialize)]
pub struct QuantReport {
    pub bits: u8,
    pub tensors: usize,
    pub bytes_before: u64,
    pub bytes_after: u64,
    pub compression: f64,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct QuantHeader {
    bits: u8,
}

pub fn bits(dir: &Path) -> Result<Option<u8>> {
    let config = dir.join(QUANT_CONFIG);
    if config.exists() {
        let header: QuantHeader = serde_json::from_str(&fs::read_to_string(config)?)?;
        if !matches!(header.bits, 4 | 8) {
            return Err(AiError::Invalid(format!(
                "unsupported quantization width {}; use 4 or 8",
                header.bits
            )));
        }
        return Ok(Some(header.bits));
    }
    for bits in [8u8, 4u8] {
        if dir.join(format!("model.q{bits}")).exists() {
            return Ok(Some(bits));
        }
    }
    Ok(None)
}

pub fn quantize_dir(source: &Path, out: &Path, bits: u8) -> Result<QuantReport> {
    if !matches!(bits, 4 | 8) {
        return Err(AiError::Invalid("quantization bits must be 4 or 8".into()));
    }
    let model = CortexModel::load(source)?;
    let weights = model.weights();
    if weights.is_empty() {
        return Err(AiError::Invalid("model has no weights".into()));
    }
    fs::create_dir_all(out)?;
    let before = source
        .join(crate::MODEL_FILE)
        .metadata()
        .map(|m| m.len())
        .unwrap_or(0);
    let path = out.join(format!("model.q{bits}"));
    let mut file = fs::File::create(&path)?;
    file.write_all(MAGIC)?;
    file.write_all(&VERSION.to_le_bytes())?;
    file.write_all(&[bits])?;
    file.write_all(&(weights.len() as u32).to_le_bytes())?;
    let mut names: Vec<_> = weights.keys().cloned().collect();
    names.sort();
    for name in names {
        let tensor = &weights[&name];
        let shape = tensor.dims().to_vec();
        if shape.len() > u8::MAX as usize {
            return Err(AiError::Invalid(format!("{name} has too many dimensions")));
        }
        let values = tensor.flatten_all()?.to_vec1::<f32>()?;
        let (scale, data) = encode(&values, bits)?;
        let name = name.as_bytes();
        file.write_all(&(name.len() as u32).to_le_bytes())?;
        file.write_all(name)?;
        file.write_all(&[shape.len() as u8])?;
        for dim in &shape {
            file.write_all(&(*dim as u32).to_le_bytes())?;
        }
        file.write_all(&scale.to_le_bytes())?;
        file.write_all(&(data.len() as u32).to_le_bytes())?;
        file.write_all(&data)?;
    }
    file.flush()?;
    drop(file);

    for file in [CONFIG_FILE, TOKENIZER_FILE, LORA_FILE, LORA_WEIGHTS_FILE] {
        if source != out && source.join(file).exists() {
            fs::copy(source.join(file), out.join(file))?;
        }
    }
    fs::write(
        out.join(QUANT_CONFIG),
        serde_json::to_string_pretty(&QuantHeader { bits })?,
    )?;
    let after = path.metadata()?.len();
    Ok(QuantReport {
        bits,
        tensors: weights.len(),
        bytes_before: before,
        bytes_after: after,
        compression: if after == 0 {
            0.0
        } else {
            before as f64 / after as f64
        },
    })
}

pub fn load_quantized(dir: &Path) -> Result<HashMap<String, Tensor>> {
    let Some(bits) = bits(dir)? else {
        return Ok(HashMap::new());
    };
    let path = dir.join(format!("model.q{bits}"));
    let mut file = fs::File::open(&path)?;
    let mut magic = [0u8; 8];
    file.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(AiError::Invalid(format!(
            "{} is not a Cortex quantized checkpoint",
            path.display()
        )));
    }
    let mut version = [0u8; 4];
    file.read_exact(&mut version)?;
    if u32::from_le_bytes(version) != VERSION {
        return Err(AiError::Invalid(
            "unsupported quantized checkpoint version".into(),
        ));
    }
    let mut width = [0u8; 1];
    file.read_exact(&mut width)?;
    if width[0] != bits {
        return Err(AiError::Invalid(
            "quantized width does not match metadata".into(),
        ));
    }
    let mut count = [0u8; 4];
    file.read_exact(&mut count)?;
    let count = u32::from_le_bytes(count) as usize;
    let mut weights = HashMap::with_capacity(count);
    for _ in 0..count {
        let name = read_string(&mut file)?;
        let mut rank = [0u8; 1];
        file.read_exact(&mut rank)?;
        let mut shape = Vec::with_capacity(rank[0] as usize);
        for _ in 0..rank[0] {
            let mut dim = [0u8; 4];
            file.read_exact(&mut dim)?;
            shape.push(u32::from_le_bytes(dim) as usize);
        }
        let mut scale = [0u8; 4];
        file.read_exact(&mut scale)?;
        let scale = f32::from_le_bytes(scale);
        let mut len = [0u8; 4];
        file.read_exact(&mut len)?;
        let mut data = vec![0u8; u32::from_le_bytes(len) as usize];
        file.read_exact(&mut data)?;
        let values = decode(&data, bits, shape.iter().product::<usize>(), scale)?;
        let tensor = Tensor::from_vec(values, shape, &Device::Cpu)?;
        weights.insert(name, tensor);
    }
    Ok(weights)
}

fn encode(values: &[f32], bits: u8) -> Result<(f32, Vec<u8>)> {
    let max = values
        .iter()
        .fold(0.0f32, |acc, value| acc.max(value.abs()));
    let levels = if bits == 8 { 127.0 } else { 7.0 };
    let scale = if max > 0.0 { max / levels } else { 1.0 };
    if bits == 8 {
        let data = values
            .iter()
            .map(|value| (value / scale).round().clamp(-127.0, 127.0) as i8 as u8)
            .collect();
        return Ok((scale, data));
    }
    let mut data = Vec::with_capacity(values.len().div_ceil(2));
    for pair in values.chunks(2) {
        let low = quantize_nibble(pair[0], scale);
        let high = pair
            .get(1)
            .copied()
            .map_or(0, |value| quantize_nibble(value, scale));
        data.push(low | (high << 4));
    }
    Ok((scale, data))
}

fn quantize_nibble(value: f32, scale: f32) -> u8 {
    ((value / scale).round().clamp(-7.0, 7.0) as i8 + 8) as u8
}

fn decode(data: &[u8], bits: u8, count: usize, scale: f32) -> Result<Vec<f32>> {
    if bits == 8 {
        if data.len() != count {
            return Err(AiError::Invalid(
                "int8 tensor data has the wrong length".into(),
            ));
        }
        return Ok(data
            .iter()
            .map(|byte| (*byte as i8) as f32 * scale)
            .collect());
    }
    if data.len() != count.div_ceil(2) {
        return Err(AiError::Invalid(
            "int4 tensor data has the wrong length".into(),
        ));
    }
    let mut values = Vec::with_capacity(count);
    for byte in data {
        values.push(((byte & 0x0f) as i8 - 8) as f32 * scale);
        if values.len() < count {
            values.push(((byte >> 4) as i8 - 8) as f32 * scale);
        }
    }
    Ok(values)
}

fn read_string(file: &mut fs::File) -> Result<String> {
    let mut len = [0u8; 4];
    file.read_exact(&mut len)?;
    let mut bytes = vec![0u8; u32::from_le_bytes(len) as usize];
    file.read_exact(&mut bytes)?;
    String::from_utf8(bytes).map_err(|_| AiError::Invalid("invalid tensor name".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantized_checkpoint_roundtrips_through_model_loader() {
        use crate::{ModelConfig, TOKENIZER_FILE};
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let out = root.path().join("q8");
        let config = ModelConfig::tiny(64, 16);
        let model = CortexModel::new(config).unwrap();
        model.save(&source).unwrap();
        let report = quantize_dir(&source, &out, 8).unwrap();
        assert_eq!(report.bits, 8);
        assert!(report.compression > 1.0);
        assert!(!out.join(TOKENIZER_FILE).exists());
        let loaded = CortexModel::load(&out).unwrap();
        assert_eq!(loaded.quantized_bits(), Some(8));
        let tokens = Tensor::from_vec(vec![1u32, 2, 3], (1, 3), &Device::Cpu).unwrap();
        assert_eq!(loaded.forward(&tokens).unwrap().dims(), &[1, 3, 64]);
    }

    #[test]
    fn int8_and_int4_roundtrip_preserve_shape_and_scale() {
        for bits in [8, 4] {
            let values = vec![-1.0, -0.25, 0.0, 0.25, 1.0];
            let (scale, data) = encode(&values, bits).unwrap();
            let decoded = decode(&data, bits, values.len(), scale).unwrap();
            assert_eq!(decoded.len(), values.len());
            for (actual, expected) in decoded.iter().zip(values.iter()) {
                assert!((actual - expected).abs() <= 0.2, "{actual} vs {expected}");
            }
        }
    }
}
