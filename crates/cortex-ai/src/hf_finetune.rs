//! Full fine-tuning for Hugging Face Llama/Mistral checkpoints.

use std::fs;
use std::path::Path;
use std::time::Instant;

use candle_core::{DType, Device, Tensor};
use candle_nn::{AdamW, Optimizer, VarBuilder, VarMap};
use candle_transformers::models::llama::{Cache, Config as LlamaRuntimeConfig, Llama, LlamaConfig};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::Serialize;
use serde_json::Value;

use crate::{
    AiError, CONFIG_FILE, Result, TOKENIZER_FILE, TrainConfig, clip_gradients, load_tokenizer,
    scheduled_lr,
};

#[derive(Clone, Debug, Serialize)]
pub struct HfFinetuneReport {
    pub steps: usize,
    pub tokens: usize,
    pub parameters: usize,
    pub final_loss: f32,
    pub best_train_loss: f32,
    pub resumed: bool,
    pub elapsed_ms: u64,
}

pub fn is_trainable_hf(dir: &Path) -> bool {
    crate::hf_generate::is_causal_lm(dir)
}

pub fn finetune_hf(
    text: &str,
    source_dir: &Path,
    out_dir: &Path,
    train: &TrainConfig,
) -> Result<HfFinetuneReport> {
    if text.trim().is_empty() {
        return Err(AiError::Invalid("fine-tuning text is empty".into()));
    }
    if train.steps == 0 || train.batch_size == 0 || train.seq_len < 2 {
        return Err(AiError::Invalid(
            "steps, batch_size and seq_len must be positive".into(),
        ));
    }
    let started = Instant::now();
    let resume = train.resume && out_dir.join(CONFIG_FILE).exists();
    let load_dir = if resume { out_dir } else { source_dir };
    let text_json = fs::read_to_string(load_dir.join(CONFIG_FILE))?;
    let mut value: Value = serde_json::from_str(&text_json)?;
    crate::hf_weights::reject_quantized(&value)?;
    crate::hf_generate::fill_defaults(&mut value);
    let config: LlamaConfig = serde_json::from_value(value)?;
    let runtime: LlamaRuntimeConfig = config.clone().into_config(false);
    let tokenizer = load_tokenizer(&load_dir.join(TOKENIZER_FILE))?;
    if train.seq_len > runtime.max_position_embeddings {
        return Err(AiError::Invalid(format!(
            "seq_len {} exceeds max_position_embeddings {}",
            train.seq_len, runtime.max_position_embeddings
        )));
    }
    let mut varmap = VarMap::new();
    let vb = VarBuilder::from_varmap(&varmap, DType::F32, &Device::Cpu);
    let model = Llama::load(vb, &runtime).map_err(crate::hf_weights::map_load_error)?;
    let weights = load_dir.join(crate::MODEL_FILE);
    if !weights.exists() {
        return Err(AiError::Invalid(
            "Hugging Face fine-tuning currently needs model.safetensors; sharded or PyTorch checkpoints are inference-only".into(),
        ));
    }
    // HF checkpoints are commonly BF16/F16. VarMap::load does not cast, so
    // materialize trainable F32 tensors explicitly.
    let data = unsafe { candle_core::safetensors::MmapedSafetensors::new(&weights)? };
    let names: Vec<String> = varmap.data().lock().unwrap().keys().cloned().collect();
    for name in names {
        if let Ok(value) = data.load(&name, &Device::Cpu) {
            let value = value.to_dtype(DType::F32)?;
            varmap.set_one(&name, &value)?;
        }
    }
    let ids = tokenizer.encode(text, false)?.get_ids().to_vec();
    if ids.len() <= train.seq_len {
        return Err(AiError::Invalid(format!(
            "corpus has {} tokens, need more than seq_len {}",
            ids.len(),
            train.seq_len
        )));
    }
    let parameters = varmap.all_vars().iter().map(|var| var.elem_count()).sum();
    let mut optimizer = AdamW::new_lr(varmap.all_vars(), train.learning_rate)?;
    let mut rng = StdRng::seed_from_u64(train.seed);
    let mut final_loss = f32::NAN;
    let mut best_train_loss = f32::INFINITY;
    for step in 0..train.steps {
        optimizer.set_learning_rate(scheduled_lr(
            train.learning_rate,
            step,
            train.steps,
            train.warmup_steps,
            train.min_lr_ratio,
        ));
        let mut inputs = Vec::with_capacity(train.batch_size * train.seq_len);
        let mut targets = Vec::with_capacity(train.batch_size * train.seq_len);
        for _ in 0..train.batch_size {
            let start = rng.random_range(0..=ids.len() - train.seq_len - 1);
            let window = &ids[start..start + train.seq_len + 1];
            inputs.extend_from_slice(&window[..train.seq_len]);
            targets.extend_from_slice(&window[1..]);
        }
        let input = Tensor::from_vec(inputs, (train.batch_size, train.seq_len), &Device::Cpu)?;
        let target = Tensor::from_vec(targets, (train.batch_size, train.seq_len), &Device::Cpu)?;
        // Candle's Llama forward returns only the last position. Walk the
        // window one token at a time so every target position contributes to
        // the loss while the KV cache carries the prefix.
        let mut cache = Cache::new(true, DType::F32, &runtime, &Device::Cpu)?;
        let mut loss: Option<Tensor> = None;
        for position in 0..train.seq_len {
            let token = input.narrow(1, position, 1)?;
            let logits = model.forward(&token, position, &mut cache)?;
            let target = target.narrow(1, position, 1)?.flatten_all()?;
            let step_loss = candle_nn::loss::cross_entropy(&logits, &target)?;
            loss = Some(match loss {
                Some(total) => total.add(&step_loss)?,
                None => step_loss,
            });
        }
        let loss = loss.ok_or_else(|| AiError::Invalid("empty training window".into()))?;
        let loss = loss.affine(1.0 / train.seq_len as f64, 0.0)?;
        let mut grads = loss.backward()?;
        clip_gradients(&mut grads, train.grad_clip)?;
        optimizer.step(&grads)?;
        final_loss = loss.to_scalar::<f32>()?;
        best_train_loss = best_train_loss.min(final_loss);
    }
    fs::create_dir_all(out_dir)?;
    fs::copy(load_dir.join(TOKENIZER_FILE), out_dir.join(TOKENIZER_FILE))?;
    fs::write(out_dir.join(CONFIG_FILE), &text_json)?;
    varmap.save(out_dir.join(crate::MODEL_FILE))?;
    Ok(HfFinetuneReport {
        steps: train.steps,
        tokens: ids.len(),
        parameters,
        final_loss,
        best_train_loss,
        resumed: resume,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hf_generate::HfCausalModel;
    use crate::{GenerateOptions, TOKENIZER_FILE, train_tokenizer};

    #[test]
    fn full_finetune_updates_a_tiny_llama_checkpoint() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let out = root.path().join("out");
        fs::create_dir_all(&source).unwrap();
        let config_json = serde_json::json!({
            "model_type": "llama",
            "vocab_size": 300,
            "hidden_size": 16,
            "intermediate_size": 32,
            "num_hidden_layers": 1,
            "num_attention_heads": 4,
            "num_key_value_heads": 2,
            "rms_norm_eps": 1e-5,
            "rope_theta": 10000.0,
            "max_position_embeddings": 32,
            "bos_token_id": 1,
            "eos_token_id": 2,
            "tie_word_embeddings": false
        });
        fs::write(
            source.join(CONFIG_FILE),
            serde_json::to_string(&config_json).unwrap(),
        )
        .unwrap();
        let config: LlamaConfig = serde_json::from_value(config_json).unwrap();
        let runtime = config.into_config(false);
        let varmap = VarMap::new();
        let vb = VarBuilder::from_varmap(&varmap, DType::F32, &Device::Cpu);
        Llama::load(vb, &runtime).unwrap();
        varmap.save(source.join(crate::MODEL_FILE)).unwrap();
        let tokenizer =
            train_tokenizer("Cairo is the capital of Egypt. ".repeat(40).as_str(), 300).unwrap();
        tokenizer.save(source.join(TOKENIZER_FILE), true).unwrap();
        let text = "Cairo is the capital of Egypt. ".repeat(40);
        let report = finetune_hf(
            &text,
            &source,
            &out,
            &TrainConfig {
                steps: 1,
                batch_size: 1,
                seq_len: 8,
                learning_rate: 1e-3,
                validation_fraction: 0.0,
                ..TrainConfig::default()
            },
        )
        .unwrap();
        assert_eq!(report.steps, 1);
        assert!(report.final_loss.is_finite());
        assert!(out.join(crate::MODEL_FILE).is_file());
        let model = HfCausalModel::load(&out).unwrap();
        let generated = model
            .generate(
                "Cairo",
                &GenerateOptions {
                    max_new_tokens: 2,
                    ..GenerateOptions::default()
                },
            )
            .unwrap();
        assert!(!generated.text.is_empty());
    }
}
