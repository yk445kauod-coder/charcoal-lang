//! Inference adapter for Hugging Face Llama-family causal language models.

use std::fs;
use std::path::Path;
use std::time::Instant;

use candle_core::{DType, Device, Tensor};
use candle_transformers::models::llama::{
    Cache, Config as LlamaRuntimeConfig, Llama, LlamaConfig, LlamaEosToks,
};
use rand::SeedableRng;
use rand::rngs::StdRng;
use serde_json::Value;

use crate::{
    AiError, GenerateOptions, Generation, Result, TOKENIZER_FILE, Tokenizer, load_tokenizer,
    sample_token,
};

pub struct HfCausalModel {
    config: LlamaConfig,
    runtime: LlamaRuntimeConfig,
    model: Llama,
    tokenizer: Tokenizer,
    device: Device,
}

pub fn is_causal_lm(dir: &Path) -> bool {
    let Ok(text) = fs::read_to_string(dir.join(crate::CONFIG_FILE)) else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    matches!(
        value.get("model_type").and_then(Value::as_str),
        Some("llama" | "mistral")
    )
}

impl HfCausalModel {
    pub fn load(dir: &Path) -> Result<Self> {
        Self::load_on(dir, Device::Cpu)
    }

    /// Load a Hugging Face causal model onto an explicit device.
    pub fn load_on(dir: &Path, device: Device) -> Result<Self> {
        let text = fs::read_to_string(dir.join(crate::CONFIG_FILE))?;
        let mut value: Value = serde_json::from_str(&text)?;
        let model_type = value
            .get("model_type")
            .and_then(Value::as_str)
            .unwrap_or("llama");
        if !matches!(model_type, "llama" | "mistral") {
            return Err(AiError::Invalid(format!(
                "unsupported Hugging Face causal model type '{model_type}'; supported: llama, mistral"
            )));
        }
        crate::hf_weights::reject_quantized(&value)?;
        fill_defaults(&mut value);
        let config: LlamaConfig = serde_json::from_value(value)?;
        let runtime = config.clone().into_config(false);
        let vb = crate::hf_weights::load_var_builder_on(dir, &device)?;
        let model = Llama::load(vb, &runtime).map_err(crate::hf_weights::map_load_error)?;
        let tokenizer = load_tokenizer(&dir.join(TOKENIZER_FILE))?;
        Ok(Self {
            config,
            runtime,
            model,
            tokenizer,
            device,
        })
    }

    pub fn tokenizer(&self) -> &Tokenizer {
        &self.tokenizer
    }

    pub fn config(&self) -> &LlamaConfig {
        &self.config
    }

    /// Approximate parameter count from the architecture, excluding tied output
    /// weights when the checkpoint reuses the token embedding matrix.
    pub fn parameter_count(&self) -> usize {
        parameter_count(&self.config)
    }

    fn eos_token(&self, token: u32) -> bool {
        match &self.config.eos_token_id {
            Some(LlamaEosToks::Single(id)) => *id == token,
            Some(LlamaEosToks::Multiple(ids)) => ids.contains(&token),
            None => false,
        }
    }

    pub fn generate(&self, prompt: &str, options: &GenerateOptions) -> Result<Generation> {
        if options.temperature <= 0.0 || !options.temperature.is_finite() {
            return Err(AiError::Invalid("temperature must be positive".into()));
        }
        if !(0.0..=1.0).contains(&options.top_p) {
            return Err(AiError::Invalid("top_p must be in [0, 1]".into()));
        }
        if options.repetition_penalty <= 0.0 || !options.repetition_penalty.is_finite() {
            return Err(AiError::Invalid(
                "repetition penalty must be a positive finite number".into(),
            ));
        }
        let mut ids = self.tokenizer.encode(prompt, true)?.get_ids().to_vec();
        if ids.is_empty() {
            ids.push(self.config.bos_token_id.unwrap_or(0));
        }
        let max_context = self
            .runtime
            .max_position_embeddings
            .saturating_sub(1)
            .max(1);
        if ids.len() > max_context {
            ids = ids[ids.len() - max_context..].to_vec();
        }
        let prompt_tokens = ids.len();
        let stops = crate::encode_stop_sequences(&self.tokenizer, options);
        let mut cache = Cache::new(true, DType::F32, &self.runtime, &self.device)?;
        let mut rng = StdRng::seed_from_u64(options.seed);
        let mut first = true;
        for _ in 0..options.max_new_tokens {
            if options
                .deadline
                .is_some_and(|deadline| Instant::now() >= deadline)
            {
                return Err(AiError::Timeout);
            }
            if ids.len() >= self.runtime.max_position_embeddings {
                break;
            }
            let (input_ids, index_pos) = if first {
                (ids.clone(), 0)
            } else {
                (vec![*ids.last().unwrap_or(&0)], ids.len() - 1)
            };
            let input = Tensor::from_vec(input_ids.clone(), (1, input_ids.len()), &self.device)?;
            let logits = self.model.forward(&input, index_pos, &mut cache)?;
            let values = logits.squeeze(0)?.to_vec1::<f32>()?;
            let next = sample_token(&values, options, &ids, &mut rng)? as u32;
            ids.push(next);
            first = false;
            if self.eos_token(next) || crate::take_stop(&mut ids, &stops) {
                break;
            }
        }
        let prompt_text = self.tokenizer.decode(&ids[..prompt_tokens], true)?;
        let text = self.tokenizer.decode(&ids, true)?;
        let completion = text.strip_prefix(&prompt_text).unwrap_or(&text).to_string();
        Ok(Generation {
            text,
            completion,
            prompt_tokens,
            generated_tokens: ids.len() - prompt_tokens,
        })
    }
}

pub fn parameter_count(config: &LlamaConfig) -> usize {
    let hidden = config.hidden_size;
    let intermediate = config.intermediate_size;
    let layers = config.num_hidden_layers;
    let embeddings = config.vocab_size.saturating_mul(hidden);
    let per_layer = hidden
        .saturating_mul(hidden)
        .saturating_mul(4)
        .saturating_add(hidden.saturating_mul(intermediate).saturating_mul(3));
    let norms = hidden.saturating_mul(layers).saturating_mul(2);
    embeddings
        .saturating_add(per_layer.saturating_mul(layers))
        .saturating_add(norms)
        .saturating_add(hidden)
}

pub(crate) fn fill_defaults(value: &mut Value) {
    let Some(object) = value.as_object_mut() else {
        return;
    };
    let defaults = [
        ("max_position_embeddings", Value::from(4096)),
        ("rope_theta", Value::from(10_000.0)),
        ("rms_norm_eps", Value::from(1e-5)),
        ("num_key_value_heads", Value::Null),
        ("bos_token_id", Value::Null),
        ("eos_token_id", Value::Null),
        ("rope_scaling", Value::Null),
        ("tie_word_embeddings", Value::from(false)),
    ];
    for (key, default) in defaults {
        object.entry(key).or_insert(default);
    }
    if object
        .get("num_key_value_heads")
        .is_some_and(Value::is_null)
        && let Some(heads) = object.get("num_attention_heads").cloned()
    {
        object.insert("num_key_value_heads".into(), heads);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::train_tokenizer;
    use candle_nn::{VarBuilder, VarMap};

    #[test]
    fn rejects_quantized_config_before_loading_weights() {
        let dir = tempfile::tempdir().unwrap();
        let config_json = serde_json::json!({
            "model_type": "llama",
            "vocab_size": 300,
            "hidden_size": 16,
            "intermediate_size": 32,
            "num_hidden_layers": 1,
            "num_attention_heads": 4,
            "quantization_config": {"quant_method": "bitsandbytes", "load_in_4bit": true}
        });
        std::fs::write(
            dir.path().join(crate::CONFIG_FILE),
            serde_json::to_string(&config_json).unwrap(),
        )
        .unwrap();
        let error = match HfCausalModel::load(dir.path()) {
            Ok(_) => panic!("quantized model should be rejected"),
            Err(error) => error.to_string(),
        };
        assert!(error.contains("quantized"), "{error}");
        assert!(error.contains("full-precision"), "{error}");
    }

    #[test]
    fn loads_a_tiny_llama_checkpoint_and_generates() {
        let dir = tempfile::tempdir().unwrap();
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
        std::fs::write(
            dir.path().join(crate::CONFIG_FILE),
            serde_json::to_string(&config_json).unwrap(),
        )
        .unwrap();
        let config: LlamaConfig = serde_json::from_value(config_json).unwrap();
        let runtime = config.clone().into_config(false);
        let varmap = VarMap::new();
        let vb = VarBuilder::from_varmap(&varmap, DType::F32, &Device::Cpu);
        Llama::load(vb, &runtime).unwrap();
        varmap.save(dir.path().join(crate::MODEL_FILE)).unwrap();
        let tokenizer = train_tokenizer("Cairo is the capital of Egypt.", 300).unwrap();
        tokenizer
            .save(dir.path().join(TOKENIZER_FILE), true)
            .unwrap();
        let model = HfCausalModel::load(dir.path()).unwrap();
        let generation = model
            .generate(
                "Cairo",
                &GenerateOptions {
                    max_new_tokens: 3,
                    temperature: 0.8,
                    top_k: 10,
                    top_p: 0.95,
                    seed: 7,
                    ..GenerateOptions::default()
                },
            )
            .unwrap();
        assert!(generation.text.starts_with("Cairo"));
        assert!(generation.generated_tokens <= 3);
        assert_eq!(
            generation.prompt_tokens,
            model
                .tokenizer()
                .encode("Cairo", true)
                .unwrap()
                .get_ids()
                .len()
        );
    }
}
