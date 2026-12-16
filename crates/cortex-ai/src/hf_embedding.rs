//! Inference adapter for Hugging Face embedding checkpoints.

use std::fs;
use std::path::Path;

use candle_core::{DType, Device, Tensor};
use candle_transformers::models::bert::{BertModel, Config as BertConfig};
use candle_transformers::models::distilbert::{Config as DistilBertConfig, DistilBertModel};
use candle_transformers::models::xlm_roberta::{Config as XlmRobertaConfig, XLMRobertaModel};
use serde_json::Value;

use crate::embedding::{Embedder, EmbeddingSpec};
use crate::{AiError, Result, TOKENIZER_FILE, Tokenizer, load_tokenizer};

enum Backend {
    Bert(BertModel),
    XlmRoberta(XLMRobertaModel),
    DistilBert(DistilBertModel),
}

/// Describe an embedding checkpoint without materializing its weights.
pub fn describe_config(dir: &Path) -> Result<serde_json::Value> {
    let config: Value = serde_json::from_str(&fs::read_to_string(dir.join(crate::CONFIG_FILE))?)?;
    let model_type = config
        .get("model_type")
        .and_then(Value::as_str)
        .unwrap_or("bert");
    let (hidden, layers, heads, max_seq_len, vocab) = match model_type {
        "distilbert" => (
            config.get("dim").and_then(Value::as_u64).unwrap_or(0),
            config.get("n_layers").and_then(Value::as_u64).unwrap_or(0),
            config.get("n_heads").and_then(Value::as_u64).unwrap_or(0),
            config
                .get("max_position_embeddings")
                .and_then(Value::as_u64)
                .unwrap_or(512),
            config
                .get("vocab_size")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        ),
        _ => (
            config
                .get("hidden_size")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            config
                .get("num_hidden_layers")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            config
                .get("num_attention_heads")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            config
                .get("max_position_embeddings")
                .and_then(Value::as_u64)
                .unwrap_or(512),
            config
                .get("vocab_size")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        ),
    };
    let intermediate = config
        .get("intermediate_size")
        .and_then(Value::as_u64)
        .unwrap_or(hidden.saturating_mul(4));
    let parameters = vocab
        .saturating_mul(hidden)
        .saturating_add(
            layers.saturating_mul(
                hidden
                    .saturating_mul(hidden)
                    .saturating_mul(4)
                    .saturating_add(hidden.saturating_mul(intermediate).saturating_mul(2)),
            ),
        )
        .saturating_add(hidden.saturating_mul(2));
    Ok(serde_json::json!({
        "backend": format!("hf-{model_type}"),
        "config": {
            "model_type": model_type,
            "vocab_size": vocab,
            "hidden_size": hidden,
            "num_layers": layers,
            "num_heads": heads,
            "max_seq_len": max_seq_len,
        },
        "parameters": parameters,
        "vocab_size": vocab,
        "quantized": crate::hf_weights::quantization_method(&config),
    }))
}

pub struct HfEmbedding {
    spec: EmbeddingSpec,
    backend: Backend,
    tokenizer: Tokenizer,
    config: Value,
    device: Device,
}

/// Backwards-compatible name for the original BERT-only adapter.
pub type HfBertEmbedding = HfEmbedding;

impl HfEmbedding {
    pub fn load(dir: &Path) -> Result<Self> {
        Self::load_on(dir, Device::Cpu)
    }

    pub fn load_on(dir: &Path, device: Device) -> Result<Self> {
        let config_text = fs::read_to_string(dir.join(crate::CONFIG_FILE))?;
        let config: Value = serde_json::from_str(&config_text)?;
        let model_type = config
            .get("model_type")
            .and_then(Value::as_str)
            .unwrap_or("bert");
        crate::hf_weights::reject_quantized(&config)?;
        let vb = crate::hf_weights::load_var_builder_on(dir, &device)?;
        let (backend, dimension, max_seq_len, kind) = match model_type {
            "bert" => {
                let cfg: BertConfig = serde_json::from_value(config.clone())?;
                validate_dims(
                    cfg.hidden_size,
                    cfg.num_hidden_layers,
                    cfg.max_position_embeddings,
                )?;
                let model = BertModel::load(vb, &cfg).map_err(crate::hf_weights::map_load_error)?;
                let dimension = cfg.hidden_size;
                let max_seq_len = cfg.max_position_embeddings;
                (Backend::Bert(model), dimension, max_seq_len, "hf-bert")
            }
            "xlm-roberta" => {
                let cfg: XlmRobertaConfig = serde_json::from_value(config.clone())?;
                validate_dims(
                    cfg.hidden_size,
                    cfg.num_hidden_layers,
                    cfg.max_position_embeddings,
                )?;
                let model = XLMRobertaModel::new(&cfg, vb.pp("roberta"))
                    .or_else(|_| XLMRobertaModel::new(&cfg, vb.clone()))
                    .map_err(crate::hf_weights::map_load_error)?;
                let dimension = cfg.hidden_size;
                let max_seq_len = cfg.max_position_embeddings;
                (
                    Backend::XlmRoberta(model),
                    dimension,
                    max_seq_len,
                    "hf-xlm-roberta",
                )
            }
            "distilbert" => {
                let cfg: DistilBertConfig = serde_json::from_value(config.clone())?;
                let max_seq_len = config
                    .get("max_position_embeddings")
                    .and_then(Value::as_u64)
                    .unwrap_or(512) as usize;
                if cfg.dim == 0 || max_seq_len == 0 {
                    return Err(AiError::Invalid(
                        "Hugging Face DistilBERT config has zero dimensions".into(),
                    ));
                }
                let model =
                    DistilBertModel::load(vb, &cfg).map_err(crate::hf_weights::map_load_error)?;
                let dimension = cfg.dim;
                (
                    Backend::DistilBert(model),
                    dimension,
                    max_seq_len,
                    "hf-distilbert",
                )
            }
            other => {
                return Err(AiError::Invalid(format!(
                    "unsupported Hugging Face embedding model type '{other}'; supported: bert, xlm-roberta, distilbert"
                )));
            }
        };
        let tokenizer = load_tokenizer(&dir.join(TOKENIZER_FILE))?;
        let spec = EmbeddingSpec {
            kind: kind.into(),
            dimension,
            max_seq_len,
            pooling: "mean".into(),
            normalize: true,
            config: config.clone(),
        };
        spec.validate()?;
        Ok(Self {
            spec,
            backend,
            tokenizer,
            config,
            device,
        })
    }

    pub fn config(&self) -> &Value {
        &self.config
    }

    pub fn tokenizer(&self) -> &Tokenizer {
        &self.tokenizer
    }

    fn encode(&self, text: &str) -> Result<Vec<u32>> {
        let mut ids = self.tokenizer.encode(text, true)?.get_ids().to_vec();
        if ids.is_empty() {
            return Err(AiError::Invalid("text tokenizes to nothing".into()));
        }
        ids.truncate(self.spec.max_seq_len);
        Ok(ids)
    }

    fn embed_sequences(&self, sequences: &[Vec<u32>]) -> Result<Vec<Vec<f32>>> {
        if sequences.is_empty() {
            return Ok(Vec::new());
        }
        let max_len = sequences.iter().map(Vec::len).max().unwrap_or(0);
        if max_len == 0 {
            return Err(AiError::Invalid("cannot embed empty sequences".into()));
        }
        let batch = sequences.len();
        let mut tokens = vec![0u32; batch * max_len];
        let mut mask = vec![0f32; batch * max_len];
        for (row, sequence) in sequences.iter().enumerate() {
            for (column, token) in sequence.iter().enumerate() {
                tokens[row * max_len + column] = *token;
                mask[row * max_len + column] = 1.0;
            }
        }
        let input_ids = Tensor::from_vec(tokens, (batch, max_len), &self.device)?;
        let attention_mask = Tensor::from_vec(mask, (batch, max_len), &self.device)?;
        let hidden = match &self.backend {
            Backend::Bert(model) => {
                let token_type_ids = Tensor::zeros((batch, max_len), DType::U32, &self.device)?;
                model.forward(&input_ids, &token_type_ids, Some(&attention_mask))?
            }
            Backend::XlmRoberta(model) => {
                let token_type_ids = Tensor::zeros((batch, max_len), DType::U32, &self.device)?;
                model.forward(
                    &input_ids,
                    &attention_mask,
                    &token_type_ids,
                    None,
                    None,
                    None,
                )?
            }
            Backend::DistilBert(model) => {
                let padding = attention_mask.affine(-1.0, 1.0)?.to_dtype(DType::U8)?;
                model.forward(&input_ids, &padding)?
            }
        };
        let summed = hidden
            .broadcast_mul(&attention_mask.unsqueeze(2)?)?
            .sum(1)?;
        let lengths = attention_mask.sum(1)?.unsqueeze(1)?;
        let pooled = summed.broadcast_div(&lengths)?;
        let norms = pooled.sqr()?.sum(1)?.sqrt()?.affine(1.0, 1e-12)?;
        let normalized = pooled.broadcast_div(&norms.unsqueeze(1)?)?;
        Ok(normalized.to_vec2::<f32>()?)
    }
}

fn validate_dims(hidden_size: usize, layers: usize, max_positions: usize) -> Result<()> {
    if hidden_size == 0 || layers == 0 || max_positions == 0 {
        return Err(AiError::Invalid(
            "Hugging Face embedding config has zero dimensions".into(),
        ));
    }
    Ok(())
}

impl Embedder for HfEmbedding {
    fn spec(&self) -> &EmbeddingSpec {
        &self.spec
    }

    fn embed_text(&self, _tokenizer: &Tokenizer, text: &str) -> Result<Vec<f32>> {
        let sequence = self.encode(text)?;
        self.embed_sequences(&[sequence])?
            .into_iter()
            .next()
            .ok_or_else(|| AiError::Invalid("embedding model returned no vector".into()))
    }

    fn embed_texts(&self, _tokenizer: &Tokenizer, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        let mut sequences = Vec::with_capacity(texts.len());
        for text in texts {
            sequences.push(self.encode(text)?);
        }
        self.embed_sequences(&sequences)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::train_tokenizer;
    use candle_nn::{VarBuilder, VarMap};

    #[test]
    fn loads_a_tiny_bert_checkpoint_and_embeds() {
        let dir = tempfile::tempdir().unwrap();
        let config_json = serde_json::json!({
            "vocab_size": 300,
            "hidden_size": 16,
            "num_hidden_layers": 1,
            "num_attention_heads": 4,
            "intermediate_size": 32,
            "hidden_act": "gelu",
            "hidden_dropout_prob": 0.1,
            "max_position_embeddings": 32,
            "type_vocab_size": 2,
            "initializer_range": 0.02,
            "layer_norm_eps": 1e-12,
            "pad_token_id": 0,
            "position_embedding_type": "absolute",
            "use_cache": true,
            "classifier_dropout": null,
            "model_type": "bert"
        });
        std::fs::write(
            dir.path().join(crate::CONFIG_FILE),
            serde_json::to_string(&config_json).unwrap(),
        )
        .unwrap();
        let config: BertConfig = serde_json::from_value(config_json).unwrap();
        let varmap = VarMap::new();
        let vb = VarBuilder::from_varmap(&varmap, DType::F32, &Device::Cpu);
        BertModel::load(vb, &config).unwrap();
        varmap.save(dir.path().join(crate::MODEL_FILE)).unwrap();
        let tokenizer = train_tokenizer("Cairo is the capital of Egypt.", 300).unwrap();
        tokenizer
            .save(dir.path().join(TOKENIZER_FILE), true)
            .unwrap();
        let model = HfEmbedding::load(dir.path()).unwrap();
        let vector = model.embed_text(&tokenizer, "Cairo").unwrap();
        assert_eq!(vector.len(), 16);
        let norm = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-4);
    }

    #[test]
    fn loads_a_tiny_xlm_roberta_checkpoint_and_embeds() {
        let dir = tempfile::tempdir().unwrap();
        let config_json = serde_json::json!({
            "vocab_size": 300,
            "hidden_size": 16,
            "layer_norm_eps": 1e-5,
            "attention_probs_dropout_prob": 0.0,
            "hidden_dropout_prob": 0.0,
            "num_attention_heads": 4,
            "position_embedding_type": "absolute",
            "intermediate_size": 32,
            "hidden_act": "gelu",
            "num_hidden_layers": 1,
            "max_position_embeddings": 32,
            "type_vocab_size": 2,
            "pad_token_id": 0,
            "model_type": "xlm-roberta"
        });
        std::fs::write(
            dir.path().join(crate::CONFIG_FILE),
            serde_json::to_string(&config_json).unwrap(),
        )
        .unwrap();
        let config: XlmRobertaConfig = serde_json::from_value(config_json).unwrap();
        let varmap = VarMap::new();
        let vb = VarBuilder::from_varmap(&varmap, DType::F32, &Device::Cpu);
        XLMRobertaModel::new(&config, vb.pp("roberta")).unwrap();
        varmap.save(dir.path().join(crate::MODEL_FILE)).unwrap();
        let tokenizer = train_tokenizer("Cairo is the capital of Egypt.", 300).unwrap();
        tokenizer
            .save(dir.path().join(TOKENIZER_FILE), true)
            .unwrap();
        let model = HfEmbedding::load(dir.path()).unwrap();
        let vector = model.embed_text(&tokenizer, "Cairo").unwrap();
        assert_eq!(vector.len(), 16);
    }

    #[test]
    fn loads_a_tiny_distilbert_checkpoint_and_embeds() {
        let dir = tempfile::tempdir().unwrap();
        let config_json = serde_json::json!({
            "vocab_size": 300,
            "dim": 16,
            "n_layers": 1,
            "n_heads": 4,
            "hidden_dim": 32,
            "activation": "gelu",
            "max_position_embeddings": 32,
            "initializer_range": 0.02,
            "pad_token_id": 0,
            "model_type": "distilbert"
        });
        std::fs::write(
            dir.path().join(crate::CONFIG_FILE),
            serde_json::to_string(&config_json).unwrap(),
        )
        .unwrap();
        let config: DistilBertConfig = serde_json::from_value(config_json).unwrap();
        let varmap = VarMap::new();
        let vb = VarBuilder::from_varmap(&varmap, DType::F32, &Device::Cpu);
        DistilBertModel::load(vb, &config).unwrap();
        varmap.save(dir.path().join(crate::MODEL_FILE)).unwrap();
        let tokenizer = train_tokenizer("Cairo is the capital of Egypt.", 300).unwrap();
        tokenizer
            .save(dir.path().join(TOKENIZER_FILE), true)
            .unwrap();
        let model = HfEmbedding::load(dir.path()).unwrap();
        let vector = model.embed_text(&tokenizer, "Cairo").unwrap();
        assert_eq!(vector.len(), 16);
        assert!(vector.iter().all(|value| value.is_finite()));
    }
}
