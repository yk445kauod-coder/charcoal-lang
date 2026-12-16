//! Inference adapter for Hugging Face BERT-family embedding checkpoints.

use std::fs;
use std::path::Path;

use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::bert::{BertModel, Config as BertConfig};

use crate::embedding::{Embedder, EmbeddingSpec};
use crate::{AiError, Result, TOKENIZER_FILE, Tokenizer, load_tokenizer};

pub struct HfBertEmbedding {
    spec: EmbeddingSpec,
    config: BertConfig,
    model: BertModel,
    tokenizer: Tokenizer,
}

impl HfBertEmbedding {
    pub fn load(dir: &Path) -> Result<Self> {
        let config_text = fs::read_to_string(dir.join(crate::CONFIG_FILE))?;
        let config: BertConfig = serde_json::from_str(&config_text)?;
        if config.hidden_size == 0
            || config.num_hidden_layers == 0
            || config.num_attention_heads == 0
            || config.max_position_embeddings == 0
        {
            return Err(AiError::Invalid(
                "Hugging Face BERT config has zero dimensions".into(),
            ));
        }
        let weights = dir.join(crate::MODEL_FILE);
        if !weights.exists() {
            return Err(AiError::Invalid(format!(
                "{} is missing model.safetensors; convert pytorch_model.bin to safetensors first",
                dir.display()
            )));
        }
        let data = fs::read(&weights)?;
        let vb = VarBuilder::from_buffered_safetensors(data, DType::F32, &Device::Cpu)?;
        let model = BertModel::load(vb, &config)?;
        let tokenizer = load_tokenizer(&dir.join(TOKENIZER_FILE))?;
        let spec = EmbeddingSpec {
            kind: "hf-bert".into(),
            dimension: config.hidden_size,
            max_seq_len: config.max_position_embeddings,
            pooling: "mean".into(),
            normalize: true,
            config: serde_json::from_str(&config_text)?,
        };
        spec.validate()?;
        Ok(Self {
            spec,
            config,
            model,
            tokenizer,
        })
    }

    pub fn config(&self) -> &BertConfig {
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
        ids.truncate(self.config.max_position_embeddings);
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
        let input_ids = Tensor::from_vec(tokens, (batch, max_len), &Device::Cpu)?;
        let token_type_ids = Tensor::zeros((batch, max_len), DType::U32, &Device::Cpu)?;
        let attention_mask = Tensor::from_vec(mask, (batch, max_len), &Device::Cpu)?;
        let hidden = self
            .model
            .forward(&input_ids, &token_type_ids, Some(&attention_mask))?;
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

impl Embedder for HfBertEmbedding {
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
    use candle_nn::VarMap;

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
        let model = HfBertEmbedding::load(dir.path()).unwrap();
        let vector = model.embed_text(&tokenizer, "Cairo").unwrap();
        assert_eq!(vector.len(), 16);
        let norm = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-4);
    }
}
