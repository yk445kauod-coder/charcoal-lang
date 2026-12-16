//! Bi-encoder embedding models trained with an in-batch contrastive objective.

use std::fs;
use std::path::Path;
use std::time::Instant;

use candle_core::{Device, Tensor};
use candle_nn::{AdamW, Optimizer};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::{
    AiError, CortexModel, ModelConfig, Result, TOKENIZER_FILE, Tokenizer, TokenizerOptions,
    clip_gradients, load_tokenizer, scheduled_lr, train_tokenizer_with,
};

pub const EMBEDDING_CONFIG_FILE: &str = "embedding.json";
pub const MAX_PAIRS: usize = 1_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pooling {
    #[default]
    Mean,
    Cls,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmbeddingConfig {
    pub model: ModelConfig,
    #[serde(default)]
    pub pooling: Pooling,
    #[serde(default = "default_normalize")]
    pub normalize: bool,
}

fn default_normalize() -> bool {
    true
}

/// Portable description of the embedding backend stored inside a RAG index.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmbeddingSpec {
    pub kind: String,
    pub dimension: usize,
    pub max_seq_len: usize,
    pub pooling: String,
    pub normalize: bool,
    pub config: serde_json::Value,
}

impl EmbeddingSpec {
    pub fn validate(&self) -> Result<()> {
        if self.kind.trim().is_empty() {
            return Err(AiError::Invalid("embedding kind is empty".into()));
        }
        if self.dimension == 0 || self.dimension > 65_536 {
            return Err(AiError::Invalid(format!(
                "embedding dimension {} is outside 1..=65536",
                self.dimension
            )));
        }
        if self.max_seq_len == 0 {
            return Err(AiError::Invalid(
                "embedding max_seq_len must be non-zero".into(),
            ));
        }
        Ok(())
    }
}

pub trait Embedder {
    fn spec(&self) -> &EmbeddingSpec;

    fn embedding_dim(&self) -> usize {
        self.spec().dimension
    }

    fn embed_text(&self, tokenizer: &Tokenizer, text: &str) -> Result<Vec<f32>>;

    fn embed_texts(&self, tokenizer: &Tokenizer, texts: &[String]) -> Result<Vec<Vec<f32>>>;
}

impl EmbeddingConfig {
    pub fn new(model: ModelConfig) -> Self {
        Self {
            model,
            pooling: Pooling::Mean,
            normalize: true,
        }
    }

    pub fn validate(&self) -> Result<()> {
        self.model.validate()?;
        if self.model.hidden_size == 0 {
            return Err(AiError::Invalid(
                "embedding hidden size must be non-zero".into(),
            ));
        }
        Ok(())
    }
}

pub struct EmbeddingModel {
    config: EmbeddingConfig,
    spec: EmbeddingSpec,
    model: CortexModel,
}

impl EmbeddingModel {
    pub fn new(config: EmbeddingConfig) -> Result<Self> {
        Self::new_on(config, Device::Cpu)
    }

    pub fn new_on(config: EmbeddingConfig, device: Device) -> Result<Self> {
        config.validate()?;
        let model = CortexModel::new_on(config.model.clone(), None, device)?;
        let spec = EmbeddingSpec {
            kind: "cortex".into(),
            dimension: config.model.hidden_size,
            max_seq_len: config.model.max_seq_len,
            pooling: format!("{:?}", config.pooling).to_lowercase(),
            normalize: config.normalize,
            config: serde_json::to_value(&config)?,
        };
        Ok(Self {
            config,
            spec,
            model,
        })
    }

    pub fn load(dir: &Path) -> Result<Self> {
        Self::load_on(dir, Device::Cpu)
    }

    pub fn load_on(dir: &Path, device: Device) -> Result<Self> {
        let config: EmbeddingConfig =
            serde_json::from_str(&fs::read_to_string(dir.join(EMBEDDING_CONFIG_FILE))?)?;
        config.validate()?;
        let mut model = Self::new_on(config, device)?;
        model.model.load_weights(dir.join(crate::MODEL_FILE))?;
        Ok(model)
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        fs::write(
            dir.join(EMBEDDING_CONFIG_FILE),
            serde_json::to_string_pretty(&self.config)?,
        )?;
        self.model.save_weights(dir.join(crate::MODEL_FILE))?;
        Ok(())
    }

    pub fn config(&self) -> &EmbeddingConfig {
        &self.config
    }

    pub fn spec(&self) -> &EmbeddingSpec {
        &self.spec
    }

    pub fn parameter_count(&self) -> usize {
        self.model.parameter_count()
    }

    pub fn embedding_dim(&self) -> usize {
        self.config.model.hidden_size
    }

    pub fn variables(&self) -> Vec<candle_core::Var> {
        self.model.variables()
    }

    pub fn save_weights(&self, path: impl AsRef<Path>) -> Result<()> {
        self.model.save_weights(path)
    }

    pub fn load_weights(&mut self, path: impl AsRef<Path>) -> Result<()> {
        self.model.load_weights(path)
    }

    pub fn embed_text(&self, tokenizer: &Tokenizer, text: &str) -> Result<Vec<f32>> {
        let mut ids = tokenizer.encode(text, false)?.get_ids().to_vec();
        if ids.is_empty() {
            return Err(AiError::Invalid("cannot embed empty text".into()));
        }
        ids.truncate(self.config.model.max_seq_len);
        self.embed_tokens(&ids)
    }

    pub fn embed_texts(&self, tokenizer: &Tokenizer, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        let mut sequences = Vec::with_capacity(texts.len());
        for text in texts {
            let mut ids = tokenizer.encode(text.as_str(), false)?.get_ids().to_vec();
            if ids.is_empty() {
                return Err(AiError::Invalid("cannot embed empty text".into()));
            }
            ids.truncate(self.config.model.max_seq_len);
            sequences.push(ids);
        }
        self.embed_token_batch(&sequences)
    }

    pub fn embed_tokens(&self, ids: &[u32]) -> Result<Vec<f32>> {
        self.embed_token_batch(&[ids.to_vec()])?
            .into_iter()
            .next()
            .ok_or_else(|| AiError::Invalid("embedding model returned no vector".into()))
    }

    pub fn embed_token_batch(&self, sequences: &[Vec<u32>]) -> Result<Vec<Vec<f32>>> {
        if sequences.is_empty() {
            return Ok(Vec::new());
        }
        let max_len = sequences.iter().map(Vec::len).max().unwrap_or(0);
        if max_len == 0 {
            return Err(AiError::Invalid("cannot embed empty sequences".into()));
        }
        if max_len > self.config.model.max_seq_len {
            return Err(AiError::Invalid(format!(
                "embedding sequence length {max_len} exceeds max_seq_len {}",
                self.config.model.max_seq_len
            )));
        }
        let mut tokens = vec![0u32; sequences.len() * max_len];
        let mut mask = vec![0f32; sequences.len() * max_len];
        for (row, sequence) in sequences.iter().enumerate() {
            if sequence.is_empty() {
                return Err(AiError::Invalid(
                    "embedding batch contains an empty sequence".into(),
                ));
            }
            for (column, token) in sequence.iter().enumerate() {
                tokens[row * max_len + column] = *token;
                mask[row * max_len + column] = 1.0;
            }
        }
        let tokens = Tensor::from_vec(tokens, (sequences.len(), max_len), self.model.device())?;
        let mask = Tensor::from_vec(mask, (sequences.len(), max_len), self.model.device())?;
        let hidden = self.model.forward_hidden(&tokens, false, Some(&mask))?;
        let pooled = match self.config.pooling {
            Pooling::Mean => {
                let summed = hidden.broadcast_mul(&mask.unsqueeze(2)?)?.sum(1)?;
                let lengths = mask.sum(1)?.unsqueeze(1)?;
                summed.broadcast_div(&lengths)?
            }
            Pooling::Cls => hidden.narrow(1, 0, 1)?.squeeze(1)?,
        };
        let pooled = if self.config.normalize {
            let norms = pooled.sqr()?.sum(1)?.sqrt()?.affine(1.0, 1e-12)?;
            pooled.broadcast_div(&norms.unsqueeze(1)?)?
        } else {
            pooled
        };
        Ok(pooled.to_vec2::<f32>()?)
    }

    pub(crate) fn embed_tensor(&self, sequences: &[Vec<u32>]) -> Result<Tensor> {
        if sequences.is_empty() {
            return Err(AiError::Invalid("embedding batch is empty".into()));
        }
        let max_len = sequences.iter().map(Vec::len).max().unwrap_or(0);
        if max_len == 0 || max_len > self.config.model.max_seq_len {
            return Err(AiError::Invalid(format!(
                "embedding sequence length {max_len} is outside 1..={}",
                self.config.model.max_seq_len
            )));
        }
        let mut tokens = vec![0u32; sequences.len() * max_len];
        let mut mask = vec![0f32; sequences.len() * max_len];
        for (row, sequence) in sequences.iter().enumerate() {
            if sequence.is_empty() {
                return Err(AiError::Invalid(
                    "embedding batch contains an empty sequence".into(),
                ));
            }
            for (column, token) in sequence.iter().enumerate() {
                tokens[row * max_len + column] = *token;
                mask[row * max_len + column] = 1.0;
            }
        }
        let tokens = Tensor::from_vec(tokens, (sequences.len(), max_len), self.model.device())?;
        let mask = Tensor::from_vec(mask, (sequences.len(), max_len), self.model.device())?;
        let hidden = self.model.forward_hidden(&tokens, false, Some(&mask))?;
        let pooled = match self.config.pooling {
            Pooling::Mean => {
                let summed = hidden.broadcast_mul(&mask.unsqueeze(2)?)?.sum(1)?;
                let lengths = mask.sum(1)?.unsqueeze(1)?;
                summed.broadcast_div(&lengths)?
            }
            Pooling::Cls => hidden.narrow(1, 0, 1)?.squeeze(1)?,
        };
        if self.config.normalize {
            let norms = pooled.sqr()?.sum(1)?.sqrt()?.affine(1.0, 1e-12)?;
            Ok(pooled.broadcast_div(&norms.unsqueeze(1)?)?)
        } else {
            Ok(pooled)
        }
    }
}

impl Embedder for EmbeddingModel {
    fn spec(&self) -> &EmbeddingSpec {
        &self.spec
    }

    fn embed_text(&self, tokenizer: &Tokenizer, text: &str) -> Result<Vec<f32>> {
        EmbeddingModel::embed_text(self, tokenizer, text)
    }

    fn embed_texts(&self, tokenizer: &Tokenizer, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        EmbeddingModel::embed_texts(self, tokenizer, texts)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbeddingPair {
    pub query: String,
    pub positive: String,
}

pub fn parse_embedding_pairs(text: &str) -> Result<Vec<EmbeddingPair>> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(AiError::Invalid("embedding pair file is empty".into()));
    }
    let mut pairs = Vec::new();
    if trimmed.starts_with('[') {
        let rows: Vec<serde_json::Value> = serde_json::from_str(trimmed)?;
        for row in rows {
            pairs.push(pair_from_json(&row)?);
        }
    } else {
        for (line_number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('{') {
                let value: serde_json::Value = serde_json::from_str(line).map_err(|error| {
                    AiError::Invalid(format!("pair line {}: {error}", line_number + 1))
                })?;
                pairs.push(pair_from_json(&value)?);
            } else if let Some((query, positive)) = line.split_once('\t') {
                let query = query.trim();
                let positive = positive.trim();
                if query.is_empty() || positive.is_empty() {
                    return Err(AiError::Invalid(format!(
                        "pair line {} has an empty field",
                        line_number + 1
                    )));
                }
                pairs.push(EmbeddingPair {
                    query: query.to_string(),
                    positive: positive.to_string(),
                });
            } else {
                return Err(AiError::Invalid(format!(
                    "pair line {} must be JSONL or query<TAB>positive",
                    line_number + 1
                )));
            }
            if pairs.len() > MAX_PAIRS {
                return Err(AiError::Invalid(format!(
                    "embedding pair file exceeds {MAX_PAIRS} pairs"
                )));
            }
        }
    }
    if pairs.is_empty() {
        return Err(AiError::Invalid(
            "embedding pair file contains no pairs".into(),
        ));
    }
    Ok(pairs)
}

fn pair_from_json(value: &serde_json::Value) -> Result<EmbeddingPair> {
    let query = value
        .get("query")
        .or_else(|| value.get("anchor"))
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| AiError::Invalid("pair object needs a query or anchor string".into()))?;
    let positive = value
        .get("positive")
        .or_else(|| value.get("passage"))
        .or_else(|| value.get("document"))
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| {
            AiError::Invalid("pair object needs a positive, passage or document string".into())
        })?;
    if query.trim().is_empty() || positive.trim().is_empty() {
        return Err(AiError::Invalid("pair fields cannot be empty".into()));
    }
    Ok(EmbeddingPair {
        query: query.to_string(),
        positive: positive.to_string(),
    })
}

#[derive(Clone, Debug)]
pub struct EmbeddingTrainConfig {
    pub steps: usize,
    pub batch_size: usize,
    pub learning_rate: f64,
    pub seed: u64,
    pub validation_fraction: f32,
    pub grad_clip: f64,
    pub warmup_steps: usize,
    pub min_lr_ratio: f64,
    pub temperature: f64,
    pub resume: bool,
    pub arabic_normalization: bool,
}

impl Default for EmbeddingTrainConfig {
    fn default() -> Self {
        Self {
            steps: 200,
            batch_size: 16,
            learning_rate: 2e-5,
            seed: 42,
            validation_fraction: 0.1,
            grad_clip: 1.0,
            warmup_steps: 0,
            min_lr_ratio: 0.1,
            temperature: 0.05,
            resume: false,
            arabic_normalization: false,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct EmbeddingTrainReport {
    pub steps: usize,
    pub pairs: usize,
    pub train_pairs: usize,
    pub validation_pairs: usize,
    pub parameters: usize,
    pub final_loss: f32,
    pub best_train_loss: f32,
    pub validation_loss: Option<f32>,
    pub resumed: bool,
    pub elapsed_ms: u64,
}

pub fn train_embeddings(
    pairs: &[EmbeddingPair],
    out_dir: &Path,
    mut config: EmbeddingConfig,
    train: &EmbeddingTrainConfig,
) -> Result<EmbeddingTrainReport> {
    if pairs.len() < 2 {
        return Err(AiError::Invalid(
            "embedding training needs at least two pairs".into(),
        ));
    }
    if pairs.len() > MAX_PAIRS {
        return Err(AiError::Invalid(format!(
            "embedding training exceeds {MAX_PAIRS} pairs"
        )));
    }
    if train.steps == 0 || train.batch_size < 2 {
        return Err(AiError::Invalid(
            "steps must be positive and batch_size must be at least 2 for in-batch negatives"
                .into(),
        ));
    }
    if train.learning_rate <= 0.0 || !train.learning_rate.is_finite() {
        return Err(AiError::Invalid(
            "learning_rate must be positive and finite".into(),
        ));
    }
    if !(0.0..=0.5).contains(&train.validation_fraction) || !train.validation_fraction.is_finite() {
        return Err(AiError::Invalid(
            "validation_fraction must be between 0 and 0.5".into(),
        ));
    }
    if train.grad_clip < 0.0 || !train.grad_clip.is_finite() {
        return Err(AiError::Invalid(
            "grad_clip must be zero or a positive finite number".into(),
        ));
    }
    if train.warmup_steps > train.steps {
        return Err(AiError::Invalid("warmup_steps cannot exceed steps".into()));
    }
    if !(0.0..=1.0).contains(&train.min_lr_ratio) || !train.min_lr_ratio.is_finite() {
        return Err(AiError::Invalid("min_lr_ratio must be in [0, 1]".into()));
    }
    if train.temperature <= 0.0 || !train.temperature.is_finite() {
        return Err(AiError::Invalid(
            "temperature must be positive and finite".into(),
        ));
    }

    let started = Instant::now();
    fs::create_dir_all(out_dir)?;
    let tokenizer_path = out_dir.join(TOKENIZER_FILE);
    let resume = train.resume && out_dir.join(EMBEDDING_CONFIG_FILE).exists();
    let (model, tokenizer) = if resume {
        if !tokenizer_path.exists() || !out_dir.join(crate::MODEL_FILE).exists() {
            return Err(AiError::Invalid(
                "resume needs embedding.json, model.safetensors and tokenizer.json".into(),
            ));
        }
        let model = EmbeddingModel::load(out_dir)?;
        let tokenizer = load_tokenizer(&tokenizer_path)?;
        if tokenizer.get_vocab_size(true) != model.config().model.vocab_size {
            return Err(AiError::Invalid(format!(
                "tokenizer vocabulary {} does not match model vocabulary {}",
                tokenizer.get_vocab_size(true),
                model.config().model.vocab_size
            )));
        }
        (model, tokenizer)
    } else {
        let tokenizer = if tokenizer_path.exists() {
            load_tokenizer(&tokenizer_path)?
        } else {
            let corpus = pairs
                .iter()
                .map(|pair| format!("{}\n{}", pair.query, pair.positive))
                .collect::<Vec<_>>()
                .join("\n");
            let tokenizer = train_tokenizer_with(
                &corpus,
                config.model.vocab_size,
                &TokenizerOptions {
                    arabic_normalization: train.arabic_normalization,
                },
            )?;
            tokenizer.save(&tokenizer_path, true)?;
            tokenizer
        };
        config.model.vocab_size = tokenizer.get_vocab_size(true);
        config.validate()?;
        (EmbeddingModel::new(config)?, tokenizer)
    };
    if model.config().model.max_seq_len == 0 {
        return Err(AiError::Invalid("max_seq_len must be non-zero".into()));
    }

    let encode = |text: &str| -> Result<Vec<u32>> {
        let mut ids = tokenizer.encode(text, false)?.get_ids().to_vec();
        if ids.is_empty() {
            return Err(AiError::Invalid("pair text tokenizes to nothing".into()));
        }
        ids.truncate(model.config().model.max_seq_len);
        Ok(ids)
    };
    let mut encoded = Vec::with_capacity(pairs.len());
    for pair in pairs {
        encoded.push((encode(&pair.query)?, encode(&pair.positive)?));
    }
    let validation_start = if train.validation_fraction > 0.0 {
        (pairs.len() as f64 * (1.0 - train.validation_fraction as f64)).floor() as usize
    } else {
        pairs.len()
    }
    .clamp(1, pairs.len());
    if validation_start < 2 {
        return Err(AiError::Invalid(
            "embedding training needs at least two training pairs".into(),
        ));
    }
    let (train_pairs, validation_pairs) = encoded.split_at(validation_start);
    let mut optimizer = AdamW::new_lr(model.variables(), train.learning_rate)?;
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
        let mut queries = Vec::with_capacity(train.batch_size);
        let mut positives = Vec::with_capacity(train.batch_size);
        for _ in 0..train.batch_size {
            let index = rng.random_range(0..train_pairs.len());
            queries.push(train_pairs[index].0.clone());
            positives.push(train_pairs[index].1.clone());
        }
        let loss = contrastive_loss(&model, &queries, &positives, train.temperature)?;
        let mut grads = loss.backward()?;
        clip_gradients(&mut grads, train.grad_clip)?;
        optimizer.step(&grads)?;
        final_loss = loss.to_scalar::<f32>()?;
        best_train_loss = best_train_loss.min(final_loss);
    }

    let validation_loss = if validation_pairs.len() >= 2 {
        Some(
            contrastive_loss(
                &model,
                &validation_pairs
                    .iter()
                    .map(|pair| pair.0.clone())
                    .collect::<Vec<_>>(),
                &validation_pairs
                    .iter()
                    .map(|pair| pair.1.clone())
                    .collect::<Vec<_>>(),
                train.temperature,
            )?
            .to_scalar::<f32>()?,
        )
    } else {
        None
    };
    model.save(out_dir)?;
    Ok(EmbeddingTrainReport {
        steps: train.steps,
        pairs: pairs.len(),
        train_pairs: train_pairs.len(),
        validation_pairs: validation_pairs.len(),
        parameters: model.parameter_count(),
        final_loss,
        best_train_loss,
        validation_loss,
        resumed: resume,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

fn contrastive_loss(
    model: &EmbeddingModel,
    queries: &[Vec<u32>],
    positives: &[Vec<u32>],
    temperature: f64,
) -> Result<Tensor> {
    if queries.len() != positives.len() || queries.len() < 2 {
        return Err(AiError::Invalid(
            "contrastive loss needs at least two aligned query/positive pairs".into(),
        ));
    }
    let query_vectors = model.embed_tensor(queries)?;
    let positive_vectors = model.embed_tensor(positives)?;
    let logits = query_vectors
        .matmul(&positive_vectors.transpose(0, 1)?.contiguous()?)?
        .affine(1.0 / temperature, 0.0)?;
    let labels = Tensor::from_vec(
        (0..queries.len() as u32).collect::<Vec<_>>(),
        (queries.len(),),
        model.model.device(),
    )?;
    let forward = candle_nn::loss::cross_entropy(&logits, &labels)?;
    let reverse = candle_nn::loss::cross_entropy(&logits.transpose(0, 1)?.contiguous()?, &labels)?;
    Ok(forward.add(&reverse)?.affine(0.5, 0.0)?)
}

pub fn load_embedder(dir: &Path) -> Result<Box<dyn Embedder + Send + Sync>> {
    load_embedder_on(dir, Device::Cpu)
}

pub fn load_embedder_on(dir: &Path, device: Device) -> Result<Box<dyn Embedder + Send + Sync>> {
    if dir.join(EMBEDDING_CONFIG_FILE).exists() {
        Ok(Box::new(EmbeddingModel::load_on(dir, device)?))
    } else if dir.join(crate::CONFIG_FILE).exists() {
        Ok(Box::new(crate::hf_embedding::HfEmbedding::load_on(
            dir, device,
        )?))
    } else {
        Err(AiError::Invalid(format!(
            "{} has neither embedding.json nor a Hugging Face config.json",
            dir.display()
        )))
    }
}

pub fn embed_from_dir(dir: &Path, text: &str) -> Result<Vec<f32>> {
    embed_from_dir_on(dir, text, Device::Cpu)
}

pub fn embed_from_dir_on(dir: &Path, text: &str, device: Device) -> Result<Vec<f32>> {
    let model = load_embedder_on(dir, device)?;
    let tokenizer = load_tokenizer(&dir.join(TOKENIZER_FILE))?;
    model.embed_text(&tokenizer, text)
}

pub fn describe_embedding(dir: &Path) -> Result<serde_json::Value> {
    let model = load_embedder(dir)?;
    Ok(serde_json::json!({
        "spec": model.spec(),
        "dimension": model.embedding_dim(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_config() -> EmbeddingConfig {
        EmbeddingConfig::new(ModelConfig {
            vocab_size: 300,
            hidden_size: 24,
            num_layers: 1,
            num_heads: 4,
            max_seq_len: 16,
            intermediate_size: 48,
            layer_norm_eps: 1e-5,
        })
    }

    #[test]
    fn parses_tsv_and_jsonl_pairs() {
        let pairs =
            parse_embedding_pairs("q1\tp1\n{\"query\":\"q2\",\"positive\":\"p2\"}").unwrap();
        assert_eq!(pairs.len(), 2);
        assert_eq!(pairs[1].positive, "p2");
        assert!(parse_embedding_pairs("only one column").is_err());
    }

    #[test]
    fn embedding_shapes_and_normalization() {
        let model = EmbeddingModel::new(tiny_config()).unwrap();
        let vectors = model
            .embed_token_batch(&[vec![1, 2, 3], vec![4, 5]])
            .unwrap();
        assert_eq!(vectors.len(), 2);
        assert_eq!(vectors[0].len(), 24);
        for vector in &vectors {
            let norm = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
            assert!((norm - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn contrastive_training_saves_and_reloads() {
        let dir = tempfile::tempdir().unwrap();
        let pairs = vec![
            EmbeddingPair {
                query: "ما هي عاصمة مصر".into(),
                positive: "القاهرة عاصمة مصر".into(),
            },
            EmbeddingPair {
                query: "ما هو الذكاء الاصطناعي".into(),
                positive: "الذكاء الاصطناعي فرع من علوم الحاسوب".into(),
            },
            EmbeddingPair {
                query: "كيف يعمل المحرك".into(),
                positive: "المحرك يحول الطاقة إلى حركة".into(),
            },
            EmbeddingPair {
                query: "ما هي باريس".into(),
                positive: "باريس عاصمة فرنسا".into(),
            },
        ];
        let train = EmbeddingTrainConfig {
            steps: 3,
            batch_size: 2,
            learning_rate: 1e-3,
            seed: 7,
            ..EmbeddingTrainConfig::default()
        };
        let report = train_embeddings(&pairs, dir.path(), tiny_config(), &train).unwrap();
        assert_eq!(report.train_pairs, 3);
        assert!(report.final_loss.is_finite());
        let model = EmbeddingModel::load(dir.path()).unwrap();
        let tokenizer = load_tokenizer(&dir.path().join(TOKENIZER_FILE)).unwrap();
        let query = model.embed_text(&tokenizer, "عاصمة مصر").unwrap();
        let positive = model.embed_text(&tokenizer, "القاهرة عاصمة مصر").unwrap();
        let score: f32 = query.iter().zip(positive.iter()).map(|(a, b)| a * b).sum();
        assert!(score.is_finite());
    }
}
