//! Cortex AI runtime.
//!
//! CPU tensors, a decoder-only transformer, byte-level BPE tokenization,
//! training, generation, embeddings and RAG. Network access happens only
//! through the explicit Hugging Face client; every other path works offline.

use std::fmt;
use std::fs;
use std::path::Path;
use std::time::Instant;

use candle_core::backprop::GradStore;
use candle_nn::{AdamW, Optimizer, VarBuilder, VarMap, init};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use tokenizers::models::bpe::{BPE, BpeTrainerBuilder};
use tokenizers::pre_tokenizers::byte_level::ByteLevel;
use tokenizers::{
    AddedToken, DecoderWrapper, NormalizerWrapper, PostProcessorWrapper, PreTokenizerWrapper,
    TokenizerImpl,
};

pub use candle_core as tensor;
pub use candle_core::{DType, Device, Tensor};
pub use candle_nn as nn;
pub use tokenizers::Tokenizer;

pub mod chat;
pub mod device;
pub mod embedding;
pub mod hf;
pub mod hf_embedding;
pub mod hf_finetune;
pub mod hf_generate;
pub mod hf_weights;
pub mod normalize;
pub mod quant;
pub mod rag;
pub mod self_improve;
pub mod serve;
pub mod tuning;

pub use chat::{ChatTemplate, format_prompt, trim_completion};
pub use device::{Accelerator, DeviceSpec};
pub use embedding::{
    Embedder, EmbeddingConfig, EmbeddingModel, EmbeddingPair, EmbeddingSpec, EmbeddingTrainConfig,
    EmbeddingTrainReport, Pooling, embed_from_dir, embed_from_dir_on, load_embedder,
    load_embedder_on, parse_embedding_pairs, train_embeddings,
};
pub use hf::{DownloadReport, HfClient, HfRow, HfSplit, safe_relative_path};
pub use hf_finetune::{HfFinetuneReport, finetune_hf, is_trainable_hf};

/// Architectures this crate can load from a Hugging Face checkpoint.
pub fn is_supported_hf_model_type(model_type: &str) -> bool {
    matches!(
        model_type,
        "llama" | "mistral" | "bert" | "xlm-roberta" | "distilbert"
    )
}
pub use normalize::{TokenizerOptions, normalize_arabic};
pub use quant::{QuantReport, quantize_dir};
pub use rag::{
    ChunkOptions, Document, RagAnswer, RagIndex, RagOptions, SearchHit, SearchOptions,
    add_to_index_from_dir, build_prompt, chunk_text, collect_documents, index_from_dir, query_rag,
    search_from_index, search_from_index_with_options,
};
pub use self_improve::{
    SelfImproveConfig, SelfImproveReport, build_self_training_text, self_improve,
};
pub use tuning::{DataFormat, read_finetune_text};

pub const MODEL_FILE: &str = "model.safetensors";
pub const CONFIG_FILE: &str = "config.json";
pub const TOKENIZER_FILE: &str = "tokenizer.json";
pub const LORA_FILE: &str = "lora.json";
pub const LORA_WEIGHTS_FILE: &str = "lora.safetensors";

#[derive(Debug)]
pub enum AiError {
    Candle(candle_core::Error),
    Tokenizer(tokenizers::Error),
    Io(std::io::Error),
    Json(serde_json::Error),
    SafeTensor(safetensors::SafeTensorError),
    Http(String),
    Invalid(String),
    Timeout,
}

impl fmt::Display for AiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Candle(error) => write!(f, "{error}"),
            Self::Tokenizer(error) => write!(f, "{error}"),
            Self::Io(error) => write!(f, "{error}"),
            Self::Json(error) => write!(f, "{error}"),
            Self::SafeTensor(error) => write!(f, "{error}"),
            Self::Http(message) => f.write_str(message),
            Self::Invalid(message) => f.write_str(message),
            Self::Timeout => f.write_str("inference timed out"),
        }
    }
}

impl std::error::Error for AiError {}

impl From<candle_core::Error> for AiError {
    fn from(error: candle_core::Error) -> Self {
        Self::Candle(error)
    }
}

impl From<tokenizers::Error> for AiError {
    fn from(error: tokenizers::Error) -> Self {
        Self::Tokenizer(error)
    }
}

impl From<std::io::Error> for AiError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for AiError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

impl From<safetensors::SafeTensorError> for AiError {
    fn from(error: safetensors::SafeTensorError) -> Self {
        Self::SafeTensor(error)
    }
}

pub type Result<T> = std::result::Result<T, AiError>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelConfig {
    pub vocab_size: usize,
    pub hidden_size: usize,
    pub num_layers: usize,
    pub num_heads: usize,
    pub max_seq_len: usize,
    pub intermediate_size: usize,
    pub layer_norm_eps: f64,
}

impl ModelConfig {
    pub fn tiny(vocab_size: usize, max_seq_len: usize) -> Self {
        Self {
            vocab_size,
            hidden_size: 64,
            num_layers: 2,
            num_heads: 4,
            max_seq_len,
            intermediate_size: 256,
            layer_norm_eps: 1e-5,
        }
    }

    pub fn validate(&self) -> Result<()> {
        if self.vocab_size == 0
            || self.hidden_size == 0
            || self.num_layers == 0
            || self.num_heads == 0
            || self.max_seq_len == 0
            || self.intermediate_size == 0
        {
            return Err(AiError::Invalid("model dimensions must be non-zero".into()));
        }
        if !self.hidden_size.is_multiple_of(self.num_heads) {
            return Err(AiError::Invalid(
                "hidden_size must be divisible by num_heads".into(),
            ));
        }
        if self.layer_norm_eps <= 0.0 || !self.layer_norm_eps.is_finite() {
            return Err(AiError::Invalid("layer_norm_eps must be positive".into()));
        }
        Ok(())
    }

    pub fn head_dim(&self) -> usize {
        self.hidden_size / self.num_heads
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LoraConfig {
    pub rank: usize,
    pub alpha: f32,
    /// Base projection suffixes to adapt, e.g. `attn.qkv` or `mlp.fc1`.
    pub targets: Vec<String>,
}

impl Default for LoraConfig {
    fn default() -> Self {
        Self {
            rank: 8,
            alpha: 16.0,
            targets: vec![
                "attn.qkv".into(),
                "attn.proj".into(),
                "mlp.fc1".into(),
                "mlp.fc2".into(),
            ],
        }
    }
}

impl LoraConfig {
    pub fn validate(&self) -> Result<()> {
        if self.rank == 0 {
            return Err(AiError::Invalid("LoRA rank must be positive".into()));
        }
        if self.alpha <= 0.0 || !self.alpha.is_finite() {
            return Err(AiError::Invalid("LoRA alpha must be positive".into()));
        }
        if self.targets.is_empty() {
            return Err(AiError::Invalid("LoRA targets cannot be empty".into()));
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct GenerateOptions {
    pub max_new_tokens: usize,
    pub temperature: f32,
    pub top_k: usize,
    pub top_p: f32,
    pub seed: u64,
    pub stop_sequences: Vec<String>,
    pub deadline: Option<Instant>,
    pub repetition_penalty: f32,
    pub no_repeat_ngram: usize,
}

impl Default for GenerateOptions {
    fn default() -> Self {
        Self {
            max_new_tokens: 64,
            temperature: 0.8,
            top_k: 40,
            top_p: 0.95,
            seed: 42,
            stop_sequences: Vec::new(),
            deadline: None,
            repetition_penalty: 1.1,
            no_repeat_ngram: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Generation {
    pub text: String,
    pub completion: String,
    pub prompt_tokens: usize,
    pub generated_tokens: usize,
}

#[derive(Clone, Debug)]
pub struct TrainConfig {
    pub steps: usize,
    pub batch_size: usize,
    pub seq_len: usize,
    pub learning_rate: f64,
    pub seed: u64,
    pub validation_fraction: f32,
    pub grad_clip: f64,
    pub warmup_steps: usize,
    pub min_lr_ratio: f64,
    pub resume: bool,
    pub arabic_normalization: bool,
}

impl Default for TrainConfig {
    fn default() -> Self {
        Self {
            steps: 200,
            batch_size: 8,
            seq_len: 64,
            learning_rate: 3e-4,
            seed: 42,
            validation_fraction: 0.1,
            grad_clip: 1.0,
            warmup_steps: 0,
            min_lr_ratio: 0.1,
            resume: false,
            arabic_normalization: false,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct TrainReport {
    pub steps: usize,
    pub tokens: usize,
    pub train_tokens: usize,
    pub validation_tokens: usize,
    pub parameters: usize,
    pub final_loss: f32,
    pub best_train_loss: f32,
    pub validation_loss: Option<f32>,
    pub validation_perplexity: Option<f64>,
    pub resumed: bool,
    pub elapsed_ms: u64,
}

#[derive(Clone, Debug)]
pub struct FinetuneConfig {
    pub train: TrainConfig,
    /// `None` updates every weight. `Some` trains only low-rank adapters.
    pub lora: Option<LoraConfig>,
    /// Quantize the base checkpoint before attaching LoRA adapters.
    pub qlora_bits: Option<u8>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FinetuneReport {
    pub steps: usize,
    pub tokens: usize,
    pub train_tokens: usize,
    pub validation_tokens: usize,
    pub parameters: usize,
    pub base_parameters: usize,
    pub trainable_parameters: usize,
    pub lora_parameters: usize,
    pub quantized_bits: Option<u8>,
    pub final_loss: f32,
    pub best_train_loss: f32,
    pub validation_loss: Option<f32>,
    pub validation_perplexity: Option<f64>,
    pub resumed: bool,
    pub elapsed_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct EvalReport {
    pub loss: f32,
    pub perplexity: f64,
    pub tokens: usize,
    pub windows: usize,
}

pub struct CortexModel {
    config: ModelConfig,
    varmap: VarMap,
    device: Device,
    lora: Option<LoraConfig>,
    quantized: Option<u8>,
}

impl CortexModel {
    pub fn new(config: ModelConfig) -> Result<Self> {
        Self::new_on(config, None, Device::Cpu)
    }

    pub fn new_with_lora(config: ModelConfig, lora: Option<LoraConfig>) -> Result<Self> {
        Self::new_on(config, lora, Device::Cpu)
    }

    /// Create a model on an explicit Candle device.
    pub fn new_on(config: ModelConfig, lora: Option<LoraConfig>, device: Device) -> Result<Self> {
        config.validate()?;
        if let Some(lora) = &lora {
            lora.validate()?;
        }
        let varmap = VarMap::new();
        let vb = VarBuilder::from_varmap(&varmap, DType::F32, &device);
        let hidden = config.hidden_size;
        let vocab = config.vocab_size;
        let inter = config.intermediate_size;

        vb.get_with_hints((vocab, hidden), "tok_emb", init::DEFAULT_KAIMING_NORMAL)?;
        vb.get_with_hints(
            (config.max_seq_len, hidden),
            "pos_emb",
            init::DEFAULT_KAIMING_NORMAL,
        )?;
        for layer in 0..config.num_layers {
            let prefix = format!("layers.{layer}");
            vb.get_with_hints((hidden,), &format!("{prefix}.ln1.weight"), init::ONE)?;
            vb.get_with_hints((hidden,), &format!("{prefix}.ln1.bias"), init::ZERO)?;
            vb.get_with_hints(
                (hidden, 3 * hidden),
                &format!("{prefix}.attn.qkv.weight"),
                init::DEFAULT_KAIMING_NORMAL,
            )?;
            vb.get_with_hints(
                (3 * hidden,),
                &format!("{prefix}.attn.qkv.bias"),
                init::ZERO,
            )?;
            vb.get_with_hints(
                (hidden, hidden),
                &format!("{prefix}.attn.proj.weight"),
                init::DEFAULT_KAIMING_NORMAL,
            )?;
            vb.get_with_hints((hidden,), &format!("{prefix}.attn.proj.bias"), init::ZERO)?;
            vb.get_with_hints((hidden,), &format!("{prefix}.ln2.weight"), init::ONE)?;
            vb.get_with_hints((hidden,), &format!("{prefix}.ln2.bias"), init::ZERO)?;
            vb.get_with_hints(
                (hidden, inter),
                &format!("{prefix}.mlp.fc1.weight"),
                init::DEFAULT_KAIMING_NORMAL,
            )?;
            vb.get_with_hints((inter,), &format!("{prefix}.mlp.fc1.bias"), init::ZERO)?;
            vb.get_with_hints(
                (inter, hidden),
                &format!("{prefix}.mlp.fc2.weight"),
                init::DEFAULT_KAIMING_NORMAL,
            )?;
            vb.get_with_hints((hidden,), &format!("{prefix}.mlp.fc2.bias"), init::ZERO)?;
        }
        vb.get_with_hints((hidden,), "ln_f.weight", init::ONE)?;
        vb.get_with_hints((hidden,), "ln_f.bias", init::ZERO)?;

        let mut model = Self {
            config,
            varmap,
            device,
            lora,
            quantized: None,
        };
        model.init_lora()?;
        Ok(model)
    }

    fn init_lora(&mut self) -> Result<()> {
        let Some(lora) = self.lora.clone() else {
            return Ok(());
        };
        let hidden = self.config.hidden_size;
        let inter = self.config.intermediate_size;
        let rank = lora.rank;
        for layer in 0..self.config.num_layers {
            let prefix = format!("layers.{layer}");
            let targets = [
                ("attn.qkv", hidden, 3 * hidden),
                ("attn.proj", hidden, hidden),
                ("mlp.fc1", hidden, inter),
                ("mlp.fc2", inter, hidden),
            ];
            for (target, input, output) in targets {
                if !lora.targets.iter().any(|wanted| wanted == target) {
                    continue;
                }
                let path = format!("{prefix}.{target}");
                self.varmap.get(
                    (input, rank),
                    &format!("{path}.lora_a"),
                    init::DEFAULT_KAIMING_NORMAL,
                    DType::F32,
                    &self.device,
                )?;
                self.varmap.get(
                    (rank, output),
                    &format!("{path}.lora_b"),
                    init::ZERO,
                    DType::F32,
                    &self.device,
                )?;
            }
        }
        Ok(())
    }

    pub fn config(&self) -> &ModelConfig {
        &self.config
    }

    pub fn device(&self) -> &Device {
        &self.device
    }

    pub fn variables(&self) -> Vec<candle_core::Var> {
        self.varmap.all_vars()
    }

    /// Variables updated by the optimizer. With LoRA this is only the adapters.
    pub fn trainable_variables(&self) -> Vec<candle_core::Var> {
        if self.lora.is_none() {
            return self.variables();
        }
        let data = self.varmap.data().lock().unwrap();
        data.iter()
            .filter(|(name, _)| name.contains(".lora_"))
            .map(|(_, var)| var.clone())
            .collect()
    }

    pub fn lora_config(&self) -> Option<&LoraConfig> {
        self.lora.as_ref()
    }

    pub fn quantized_bits(&self) -> Option<u8> {
        self.quantized
    }

    pub fn attach_lora(&mut self, lora: LoraConfig) -> Result<()> {
        lora.validate()?;
        self.lora = Some(lora);
        self.init_lora()
    }

    pub fn weights(&self) -> std::collections::HashMap<String, Tensor> {
        let data = self.varmap.data().lock().unwrap();
        data.iter()
            .map(|(name, var)| (name.clone(), var.as_tensor().clone()))
            .collect()
    }

    pub fn set_weight(&mut self, name: &str, value: &Tensor) -> Result<()> {
        let value = value.to_device(&self.device)?;
        self.varmap.set_one(name, &value)?;
        Ok(())
    }

    pub fn lora_parameter_count(&self) -> usize {
        if self.lora.is_none() {
            return 0;
        }
        self.trainable_variables()
            .iter()
            .map(|var| var.elem_count())
            .sum()
    }

    pub fn parameter_count(&self) -> usize {
        self.varmap
            .all_vars()
            .iter()
            .map(|var| var.elem_count())
            .sum()
    }

    fn weight(&self, name: &str) -> Result<Tensor> {
        let data = self.varmap.data().lock().unwrap();
        data.get(name)
            .map(|var| var.as_tensor().clone())
            .ok_or_else(|| AiError::Invalid(format!("missing model weight {name}")))
    }

    fn linear(&self, path: &str, input: &Tensor) -> Result<Tensor> {
        let mut output = input.broadcast_matmul(&self.weight(&format!("{path}.weight"))?)?;
        if let Some(lora) = &self.lora
            && lora.targets.iter().any(|target| path.ends_with(target))
        {
            let a = self.weight(&format!("{path}.lora_a"))?;
            let b = self.weight(&format!("{path}.lora_b"))?;
            let delta = input.broadcast_matmul(&a)?.broadcast_matmul(&b)?;
            let scale = f64::from(lora.alpha / lora.rank as f32);
            output = output.add(&delta.affine(scale, 0.0)?)?;
        }
        Ok(output)
    }

    pub fn forward(&self, tokens: &Tensor) -> Result<Tensor> {
        let hidden = self.forward_hidden(tokens, true, None)?;
        let tok_emb = self.weight("tok_emb")?;
        Ok(hidden.broadcast_matmul(&tok_emb.transpose(0, 1)?)?)
    }

    /// Run the transformer stack and return the final hidden states.
    ///
    /// `causal` enables the triangular language-model mask. Embedding models
    /// disable it to attend bidirectionally. `attention_mask` is an optional
    /// `[batch, seq]` tensor where 1 marks a real token and 0 marks padding.
    pub fn forward_hidden(
        &self,
        tokens: &Tensor,
        causal: bool,
        attention_mask: Option<&Tensor>,
    ) -> Result<Tensor> {
        let (batch, seq_len) = match tokens.dims() {
            [batch, seq_len] => (*batch, *seq_len),
            other => {
                return Err(AiError::Invalid(format!(
                    "token tensor must be rank 2, got {other:?}"
                )));
            }
        };
        if seq_len == 0 {
            return Err(AiError::Invalid("token sequence is empty".into()));
        }
        if seq_len > self.config.max_seq_len {
            return Err(AiError::Invalid(format!(
                "sequence length {seq_len} exceeds max_seq_len {}",
                self.config.max_seq_len
            )));
        }

        let hidden = self.config.hidden_size;
        let heads = self.config.num_heads;
        let head_dim = self.config.head_dim();
        let scale = 1.0 / (head_dim as f64).sqrt();

        let tok_emb = self.weight("tok_emb")?;
        let mut x = tok_emb
            .index_select(&tokens.flatten_all()?, 0)?
            .reshape((batch, seq_len, hidden))?;
        let pos = self
            .weight("pos_emb")?
            .narrow(0, 0, seq_len)?
            .unsqueeze(0)?;
        x = x.broadcast_add(&pos)?;

        let mut mask = if causal {
            Some(
                (Tensor::tril2(seq_len, DType::F32, &self.device)?.affine(-1.0, 1.0)? * 1e9)?
                    .unsqueeze(0)?
                    .unsqueeze(0)?,
            )
        } else {
            None
        };
        if let Some(attention_mask) = attention_mask {
            if attention_mask.dims() != [batch, seq_len] {
                return Err(AiError::Invalid(format!(
                    "attention mask must have shape [{batch}, {seq_len}], got {:?}",
                    attention_mask.dims()
                )));
            }
            let padding = attention_mask
                .to_dtype(DType::F32)?
                .affine(-1.0, 1.0)?
                .affine(1e9, 0.0)?
                .unsqueeze(1)?
                .unsqueeze(1)?;
            mask = Some(match mask {
                Some(causal) => causal.broadcast_add(&padding)?,
                None => padding,
            });
        }

        for layer in 0..self.config.num_layers {
            let prefix = format!("layers.{layer}");
            let ln1_w = self.weight(&format!("{prefix}.ln1.weight"))?;
            let ln1_b = self.weight(&format!("{prefix}.ln1.bias"))?;
            let h =
                candle_nn::ops::layer_norm(&x, &ln1_w, &ln1_b, self.config.layer_norm_eps as f32)?;

            let qkv = self
                .linear(&format!("{prefix}.attn.qkv"), &h)?
                .broadcast_add(&self.weight(&format!("{prefix}.attn.qkv.bias"))?)?;
            let qkv = qkv
                .reshape((batch, seq_len, 3, heads, head_dim))?
                .permute((2, 0, 3, 1, 4))?;
            let q = qkv.narrow(0, 0, 1)?.squeeze(0)?.contiguous()?;
            let k = qkv.narrow(0, 1, 1)?.squeeze(0)?.contiguous()?;
            let v = qkv.narrow(0, 2, 1)?.squeeze(0)?.contiguous()?;

            let att = q
                .broadcast_matmul(&k.transpose(2, 3)?.contiguous()?)?
                .affine(scale, 0.0)?;
            let att = match &mask {
                Some(mask) => att.broadcast_add(mask)?,
                None => att,
            };
            let att = candle_nn::ops::softmax_last_dim(&att)?;
            let out = att
                .contiguous()?
                .broadcast_matmul(&v)?
                .transpose(1, 2)?
                .reshape((batch, seq_len, hidden))?;
            let out = self
                .linear(&format!("{prefix}.attn.proj"), &out)?
                .broadcast_add(&self.weight(&format!("{prefix}.attn.proj.bias"))?)?;
            x = x.add(&out)?;

            let ln2_w = self.weight(&format!("{prefix}.ln2.weight"))?;
            let ln2_b = self.weight(&format!("{prefix}.ln2.bias"))?;
            let h =
                candle_nn::ops::layer_norm(&x, &ln2_w, &ln2_b, self.config.layer_norm_eps as f32)?;
            let h = self
                .linear(&format!("{prefix}.mlp.fc1"), &h)?
                .broadcast_add(&self.weight(&format!("{prefix}.mlp.fc1.bias"))?)?
                .relu()?;
            let h = self
                .linear(&format!("{prefix}.mlp.fc2"), &h)?
                .broadcast_add(&self.weight(&format!("{prefix}.mlp.fc2.bias"))?)?;
            x = x.add(&h)?;
        }

        let ln_w = self.weight("ln_f.weight")?;
        let ln_b = self.weight("ln_f.bias")?;
        Ok(candle_nn::ops::layer_norm(
            &x,
            &ln_w,
            &ln_b,
            self.config.layer_norm_eps as f32,
        )?)
    }

    pub fn save_weights(&self, path: impl AsRef<Path>) -> Result<()> {
        self.varmap.save(path)?;
        Ok(())
    }

    pub fn load_weights(&mut self, path: impl AsRef<Path>) -> Result<()> {
        self.varmap.load(path)?;
        Ok(())
    }

    pub fn loss(&self, tokens: &Tensor) -> Result<Tensor> {
        let (batch, seq_len) = match tokens.dims() {
            [batch, seq_len] => (*batch, *seq_len),
            other => {
                return Err(AiError::Invalid(format!(
                    "token tensor must be rank 2, got {other:?}"
                )));
            }
        };
        if seq_len < 2 {
            return Err(AiError::Invalid(
                "training sequence needs at least two tokens".into(),
            ));
        }
        let input = tokens.narrow(1, 0, seq_len - 1)?;
        let target = tokens.narrow(1, 1, seq_len - 1)?;
        let logits = self.forward(&input)?;
        let logits = logits.reshape((batch * (seq_len - 1), self.config.vocab_size))?;
        Ok(candle_nn::loss::cross_entropy(
            &logits,
            &target.flatten_all()?,
        )?)
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        fs::write(
            dir.join(CONFIG_FILE),
            serde_json::to_string_pretty(&self.config)?,
        )?;
        if let Some(lora) = &self.lora {
            fs::write(dir.join(LORA_FILE), serde_json::to_string_pretty(lora)?)?;
        } else {
            let _ = fs::remove_file(dir.join(LORA_FILE));
        }
        if self.quantized.is_none() {
            self.varmap.save(dir.join(MODEL_FILE))?;
        }
        if self.lora.is_some() {
            self.save_lora(dir.join(LORA_WEIGHTS_FILE))?;
        }
        Ok(())
    }

    pub fn save_lora(&self, path: impl AsRef<Path>) -> Result<()> {
        let data = self.varmap.data().lock().unwrap();
        let tensors = data
            .iter()
            .filter(|(name, _)| name.contains(".lora_"))
            .map(|(name, var)| (name.as_str(), var.as_tensor()));
        safetensors::tensor::serialize_to_file(tensors, None, path.as_ref())?;
        Ok(())
    }

    fn load_lora(&mut self, path: &Path) -> Result<()> {
        let data = unsafe { candle_core::safetensors::MmapedSafetensors::new(path)? };
        let names: Vec<String> = self
            .varmap
            .data()
            .lock()
            .unwrap()
            .keys()
            .filter(|name| name.contains(".lora_"))
            .cloned()
            .collect();
        for name in names {
            if let Ok(value) = data.load(&name, &self.device) {
                self.varmap.set_one(&name, &value)?;
            }
        }
        Ok(())
    }

    pub fn load(dir: &Path) -> Result<Self> {
        Self::load_on(dir, Device::Cpu)
    }

    /// Load a checkpoint onto an explicit Candle device.
    pub fn load_on(dir: &Path, device: Device) -> Result<Self> {
        let config: ModelConfig =
            serde_json::from_str(&fs::read_to_string(dir.join(CONFIG_FILE))?)?;
        let lora = if dir.join(LORA_FILE).exists() {
            Some(serde_json::from_str::<LoraConfig>(&fs::read_to_string(
                dir.join(LORA_FILE),
            )?)?)
        } else {
            None
        };
        let quantized = quant::bits(dir)?;
        let mut model = Self::new_on(config, lora, device)?;
        if quantized.is_some() {
            for (name, value) in quant::load_quantized(dir)? {
                model.set_weight(&name, &value)?;
            }
        } else {
            model.varmap.load(dir.join(MODEL_FILE))?;
        }
        if dir.join(LORA_WEIGHTS_FILE).exists() {
            model.load_lora(&dir.join(LORA_WEIGHTS_FILE))?;
        }
        model.quantized = quantized;
        Ok(model)
    }

    pub fn generate(
        &self,
        tokenizer: &Tokenizer,
        prompt: &str,
        options: &GenerateOptions,
    ) -> Result<String> {
        Ok(self.generate_result(tokenizer, prompt, options)?.text)
    }

    pub fn generate_result(
        &self,
        tokenizer: &Tokenizer,
        prompt: &str,
        options: &GenerateOptions,
    ) -> Result<Generation> {
        if options.max_new_tokens == 0 {
            return Ok(Generation {
                text: prompt.to_string(),
                completion: String::new(),
                prompt_tokens: tokenizer.encode(prompt, false)?.get_ids().len(),
                generated_tokens: 0,
            });
        }
        if options.temperature <= 0.0 || !options.temperature.is_finite() {
            return Err(AiError::Invalid(
                "temperature must be a positive finite number".into(),
            ));
        }
        if !(0.0..=1.0).contains(&options.top_p) {
            return Err(AiError::Invalid("top_p must be in [0, 1]".into()));
        }
        if options.repetition_penalty <= 0.0 || !options.repetition_penalty.is_finite() {
            return Err(AiError::Invalid(
                "repetition penalty must be a positive finite number".into(),
            ));
        }

        let mut ids = tokenizer.encode(prompt, false)?.get_ids().to_vec();
        if ids.is_empty() {
            ids.push(0);
        }
        let prompt_tokens = ids.len();
        let eos = tokenizer.token_to_id("<eos>");
        let stops = encode_stop_sequences(tokenizer, options);
        let mut rng = StdRng::seed_from_u64(options.seed);

        for _ in 0..options.max_new_tokens {
            if options
                .deadline
                .is_some_and(|deadline| Instant::now() >= deadline)
            {
                return Err(AiError::Timeout);
            }
            let start = ids.len().saturating_sub(self.config.max_seq_len);
            let context = &ids[start..];
            let input = Tensor::from_vec(context.to_vec(), (1, context.len()), &self.device)?;
            let logits = self.forward(&input)?;
            let last = logits
                .squeeze(0)?
                .narrow(0, context.len() - 1, 1)?
                .squeeze(0)?;
            let values = last.to_vec1::<f32>()?;
            let next = sample_token(&values, options, &ids, &mut rng)?;
            ids.push(next as u32);
            if Some(next as u32) == eos || take_stop(&mut ids, &stops) {
                break;
            }
        }
        let prompt_text = tokenizer.decode(&ids[..prompt_tokens], true)?;
        let text = tokenizer.decode(&ids, true)?;
        let completion = text.strip_prefix(&prompt_text).unwrap_or(&text).to_string();
        Ok(Generation {
            text,
            completion,
            prompt_tokens,
            generated_tokens: ids.len() - prompt_tokens,
        })
    }
}

pub(crate) fn encode_stop_sequences(
    tokenizer: &Tokenizer,
    options: &GenerateOptions,
) -> Vec<Vec<u32>> {
    options
        .stop_sequences
        .iter()
        .filter_map(|stop| {
            let ids = tokenizer
                .encode(stop.as_str(), false)
                .ok()?
                .get_ids()
                .to_vec();
            (!ids.is_empty()).then_some(ids)
        })
        .collect()
}

pub(crate) fn take_stop(ids: &mut Vec<u32>, stops: &[Vec<u32>]) -> bool {
    for stop in stops {
        if ids.len() >= stop.len() && ids.ends_with(stop) {
            let keep = ids.len() - stop.len();
            ids.truncate(keep);
            return true;
        }
    }
    false
}

fn apply_sampling_constraints(
    logits: &[f32],
    options: &GenerateOptions,
    history: &[u32],
) -> Vec<f32> {
    let mut adjusted = logits.to_vec();
    if options.repetition_penalty > 1.0 {
        let seen: std::collections::HashSet<usize> =
            history.iter().map(|token| *token as usize).collect();
        for index in seen {
            if let Some(logit) = adjusted.get_mut(index) {
                *logit = if *logit > 0.0 {
                    *logit / options.repetition_penalty
                } else {
                    *logit * options.repetition_penalty
                };
            }
        }
    }
    if options.no_repeat_ngram > 0 && history.len() + 1 >= options.no_repeat_ngram {
        let n = options.no_repeat_ngram;
        let prefix = &history[history.len() + 1 - n..];
        let mut forbidden = std::collections::HashSet::new();
        for window in history.windows(n) {
            if window[..n - 1] == *prefix {
                forbidden.insert(window[n - 1] as usize);
            }
        }
        for index in forbidden {
            if let Some(logit) = adjusted.get_mut(index) {
                *logit = f32::NEG_INFINITY;
            }
        }
    }
    adjusted
}

fn sample_token(
    logits: &[f32],
    options: &GenerateOptions,
    history: &[u32],
    rng: &mut StdRng,
) -> Result<usize> {
    if logits.is_empty() {
        return Err(AiError::Invalid("model produced no logits".into()));
    }
    if logits.iter().any(|value| !value.is_finite()) {
        return Err(AiError::Invalid("model produced non-finite logits".into()));
    }
    let adjusted = apply_sampling_constraints(logits, options, history);
    let temperature = options.temperature.max(1e-5) as f64;
    let mut candidates: Vec<(usize, f64)> = adjusted
        .iter()
        .enumerate()
        .filter(|(_, value)| value.is_finite())
        .map(|(index, value)| (index, (*value as f64) / temperature))
        .collect();
    if candidates.is_empty() {
        return Err(AiError::Invalid(
            "all logits were forbidden by no-repeat-ngram".into(),
        ));
    }
    candidates.sort_by(|a, b| b.1.total_cmp(&a.1));
    if options.top_k > 0 {
        candidates.truncate(options.top_k.min(candidates.len()));
    }
    let max = candidates[0].1;
    let mut total = 0.0;
    for (_, score) in &mut candidates {
        *score = (*score - max).exp();
        total += *score;
    }
    for (_, score) in &mut candidates {
        *score /= total;
    }
    if options.top_p < 1.0 {
        let mut cumulative = 0.0;
        let mut keep = candidates.len();
        for (index, (_, probability)) in candidates.iter().enumerate() {
            cumulative += probability;
            if cumulative >= options.top_p as f64 {
                keep = index + 1;
                break;
            }
        }
        candidates.truncate(keep.max(1));
        total = candidates.iter().map(|(_, probability)| probability).sum();
        for (_, probability) in &mut candidates {
            *probability /= total;
        }
    }
    let draw = rng.random::<f64>();
    let mut cumulative = 0.0;
    for (index, probability) in &candidates {
        cumulative += probability;
        if draw <= cumulative {
            return Ok(*index);
        }
    }
    Ok(candidates.last().map(|(index, _)| *index).unwrap_or(0))
}

pub fn train_tokenizer(text: &str, vocab_size: usize) -> Result<Tokenizer> {
    train_tokenizer_with(text, vocab_size, &TokenizerOptions::default())
}

pub fn train_tokenizer_with(
    text: &str,
    vocab_size: usize,
    options: &TokenizerOptions,
) -> Result<Tokenizer> {
    if vocab_size < 256 {
        return Err(AiError::Invalid(
            "vocab_size must be at least 256 for byte-level BPE".into(),
        ));
    }
    let mut trainer = BpeTrainerBuilder::new()
        .vocab_size(vocab_size)
        .show_progress(false)
        .initial_alphabet(ByteLevel::alphabet().into_iter().collect())
        .special_tokens(vec![
            AddedToken::from("<unk>", true),
            AddedToken::from("<bos>", true),
            AddedToken::from("<eos>", true),
            AddedToken::from("<pad>", true),
        ])
        .build();
    type BpeTokenizer = TokenizerImpl<
        BPE,
        NormalizerWrapper,
        PreTokenizerWrapper,
        PostProcessorWrapper,
        DecoderWrapper,
    >;
    let model = BPE::builder()
        .unk_token("<unk>".into())
        .byte_fallback(true)
        .build()?;
    let mut tokenizer: BpeTokenizer = TokenizerImpl::new(model);
    tokenizer.with_normalizer(normalize::normalizers(options)?)?;
    tokenizer.with_pre_tokenizer(Some(ByteLevel::default().add_prefix_space(false)));
    tokenizer.with_decoder(Some(ByteLevel::default().add_prefix_space(false)));
    tokenizer.train(&mut trainer, [text].into_iter())?;
    // Literal special-token spellings in user text must survive a round trip.
    tokenizer.set_encode_special_tokens(true);
    Ok(tokenizer.into())
}

pub fn load_tokenizer(path: &Path) -> Result<Tokenizer> {
    reject_legacy_cortex_tokenizer(path)?;
    Ok(Tokenizer::from_file(path)?)
}

fn reject_legacy_cortex_tokenizer(path: &Path) -> Result<()> {
    let Some(dir) = path.parent() else {
        return Ok(());
    };
    let Ok(config) = fs::read_to_string(dir.join(CONFIG_FILE)) else {
        return Ok(());
    };
    let Ok(config) = serde_json::from_str::<serde_json::Value>(&config) else {
        return Ok(());
    };
    let is_cortex_model = config.get("model_type").is_none()
        && config.get("hidden_size").is_some()
        && config.get("num_layers").is_some();
    if !is_cortex_model {
        return Ok(());
    }
    let Ok(raw) = fs::read_to_string(path) else {
        return Ok(());
    };
    let Ok(tokenizer) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return Ok(());
    };
    let model = &tokenizer["model"];
    if model.get("type").and_then(serde_json::Value::as_str) != Some("BPE") {
        return Ok(());
    }
    let byte_fallback = model
        .get("byte_fallback")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let has_unk = model
        .get("unk_token")
        .and_then(serde_json::Value::as_str)
        .is_some();
    if !byte_fallback || !has_unk {
        return Err(AiError::Invalid(format!(
            "{} was produced by an older Cortex tokenizer without byte fallback; retrain it with Cortex 4.2.1 or newer",
            path.display()
        )));
    }
    Ok(())
}

pub fn train_text(
    text: &str,
    out_dir: &Path,
    config: ModelConfig,
    train: &TrainConfig,
) -> Result<TrainReport> {
    train_text_on(text, out_dir, config, train, &Device::Cpu)
}

/// Train a Cortex checkpoint on an explicit device.
pub fn train_text_on(
    text: &str,
    out_dir: &Path,
    mut config: ModelConfig,
    train: &TrainConfig,
    device: &Device,
) -> Result<TrainReport> {
    if text.trim().is_empty() {
        return Err(AiError::Invalid("training text is empty".into()));
    }
    if train.steps == 0 || train.batch_size == 0 || train.seq_len < 2 {
        return Err(AiError::Invalid(
            "steps, batch_size and seq_len must be positive".into(),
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

    let started = Instant::now();
    fs::create_dir_all(out_dir)?;
    let tokenizer_path = out_dir.join(TOKENIZER_FILE);
    let resume = train.resume && out_dir.join(CONFIG_FILE).exists();
    let (model, config, tokenizer) = if resume {
        if !tokenizer_path.exists() || !out_dir.join(MODEL_FILE).exists() {
            return Err(AiError::Invalid(
                "resume needs config.json, model.safetensors and tokenizer.json".into(),
            ));
        }
        let model = CortexModel::load_on(out_dir, device.clone())?;
        let tokenizer = load_tokenizer(&tokenizer_path)?;
        if tokenizer.get_vocab_size(true) != model.config().vocab_size {
            return Err(AiError::Invalid(format!(
                "tokenizer vocabulary {} does not match model vocabulary {}",
                tokenizer.get_vocab_size(true),
                model.config().vocab_size
            )));
        }
        let config = model.config().clone();
        (model, config, tokenizer)
    } else {
        let tokenizer = if tokenizer_path.exists() {
            load_tokenizer(&tokenizer_path)?
        } else {
            let tokenizer = train_tokenizer_with(
                text,
                config.vocab_size,
                &TokenizerOptions {
                    arabic_normalization: train.arabic_normalization,
                },
            )?;
            tokenizer.save(&tokenizer_path, true)?;
            tokenizer
        };
        config.vocab_size = tokenizer.get_vocab_size(true);
        config.validate()?;
        let model = CortexModel::new_on(config.clone(), None, device.clone())?;
        (model, config, tokenizer)
    };
    if train.seq_len > config.max_seq_len {
        return Err(AiError::Invalid(format!(
            "seq_len {} exceeds max_seq_len {}",
            train.seq_len, config.max_seq_len
        )));
    }

    let parameters = model.parameter_count();
    let mut optimizer = AdamW::new_lr(model.variables(), train.learning_rate)?;
    let ids = tokenizer.encode(text, false)?.get_ids().to_vec();
    if ids.len() <= train.seq_len {
        return Err(AiError::Invalid(format!(
            "corpus has {} tokens, need more than seq_len {}",
            ids.len(),
            train.seq_len
        )));
    }
    let validation_start = if train.validation_fraction > 0.0 {
        let start = (ids.len() as f64 * (1.0 - train.validation_fraction as f64)).floor() as usize;
        if start <= train.seq_len || ids.len() - start <= train.seq_len {
            return Err(AiError::Invalid(format!(
                "corpus has {} tokens, too small for a {} validation split with seq_len {}",
                ids.len(),
                train.validation_fraction,
                train.seq_len
            )));
        }
        start
    } else {
        ids.len()
    };
    let train_ids = &ids[..validation_start];
    let validation_ids = (train.validation_fraction > 0.0).then_some(&ids[validation_start..]);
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
            let start = rng.random_range(0..=train_ids.len() - train.seq_len - 1);
            let window = &train_ids[start..start + train.seq_len + 1];
            inputs.extend_from_slice(&window[..train.seq_len]);
            targets.extend_from_slice(&window[1..]);
        }
        let input = Tensor::from_vec(inputs, (train.batch_size, train.seq_len), model.device())?;
        let target = Tensor::from_vec(targets, (train.batch_size, train.seq_len), model.device())?;
        let logits = model.forward(&input)?;
        let logits = logits.reshape((train.batch_size * train.seq_len, config.vocab_size))?;
        let loss = candle_nn::loss::cross_entropy(&logits, &target.flatten_all()?)?;
        let mut grads = loss.backward()?;
        clip_gradients(&mut grads, train.grad_clip)?;
        optimizer.step(&grads)?;
        final_loss = loss.to_scalar::<f32>()?;
        best_train_loss = best_train_loss.min(final_loss);
    }

    let validation = validation_ids
        .map(|ids| evaluate_ids(&model, ids, train.batch_size, train.seq_len))
        .transpose()?;
    model.save(out_dir)?;
    Ok(TrainReport {
        steps: train.steps,
        tokens: ids.len(),
        train_tokens: train_ids.len(),
        validation_tokens: validation_ids.map_or(0, <[u32]>::len),
        parameters,
        final_loss,
        best_train_loss,
        validation_loss: validation.as_ref().map(|report| report.loss),
        validation_perplexity: validation.as_ref().map(|report| report.perplexity),
        resumed: resume,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

pub fn finetune_text(
    text: &str,
    source_dir: &Path,
    out_dir: &Path,
    config: &FinetuneConfig,
) -> Result<FinetuneReport> {
    finetune_text_on(text, source_dir, out_dir, config, &Device::Cpu)
}

/// Fine-tune a Cortex checkpoint on an explicit device.
pub fn finetune_text_on(
    text: &str,
    source_dir: &Path,
    out_dir: &Path,
    config: &FinetuneConfig,
    device: &Device,
) -> Result<FinetuneReport> {
    if text.trim().is_empty() {
        return Err(AiError::Invalid("fine-tuning text is empty".into()));
    }
    let train = &config.train;
    if train.steps == 0 || train.batch_size == 0 || train.seq_len < 2 {
        return Err(AiError::Invalid(
            "steps, batch_size and seq_len must be positive".into(),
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
    if hf_generate::is_causal_lm(source_dir) {
        return Err(AiError::Invalid(
            "Hugging Face checkpoints are not supported by Cortex LoRA yet; use a Cortex checkpoint".into(),
        ));
    }
    if !source_dir.join(CONFIG_FILE).exists() || !source_dir.join(TOKENIZER_FILE).exists() {
        return Err(AiError::Invalid(
            "fine-tuning needs a Cortex directory with config.json and tokenizer.json".into(),
        ));
    }

    let started = Instant::now();
    let resume = train.resume && out_dir.join(CONFIG_FILE).exists();
    let load_dir = if resume { out_dir } else { source_dir };
    if let Some(bits) = config.qlora_bits {
        quant::quantize_dir(source_dir, out_dir, bits)?;
    } else if out_dir != source_dir {
        fs::create_dir_all(out_dir)?;
        fs::copy(
            source_dir.join(TOKENIZER_FILE),
            out_dir.join(TOKENIZER_FILE),
        )?;
    }
    let mut model = CortexModel::load_on(
        if config.qlora_bits.is_some() {
            out_dir
        } else {
            load_dir
        },
        device.clone(),
    )?;
    if let Some(lora) = &config.lora {
        if model.lora_config().is_none() {
            model.attach_lora(lora.clone())?;
        }
    } else if config.qlora_bits.is_some() && model.lora_config().is_none() {
        model.attach_lora(LoraConfig::default())?;
    }
    let tokenizer = load_tokenizer(&load_dir.join(TOKENIZER_FILE))?;
    if tokenizer.get_vocab_size(true) != model.config().vocab_size {
        return Err(AiError::Invalid(format!(
            "tokenizer vocabulary {} does not match model vocabulary {}",
            tokenizer.get_vocab_size(true),
            model.config().vocab_size
        )));
    }
    if train.seq_len > model.config().max_seq_len {
        return Err(AiError::Invalid(format!(
            "seq_len {} exceeds max_seq_len {}",
            train.seq_len,
            model.config().max_seq_len
        )));
    }
    let ids = tokenizer.encode(text, false)?.get_ids().to_vec();
    if ids.len() <= train.seq_len {
        return Err(AiError::Invalid(format!(
            "corpus has {} tokens, need more than seq_len {}",
            ids.len(),
            train.seq_len
        )));
    }
    let validation_start = if train.validation_fraction > 0.0 {
        let start = (ids.len() as f64 * (1.0 - train.validation_fraction as f64)).floor() as usize;
        if start <= train.seq_len || ids.len() - start <= train.seq_len {
            return Err(AiError::Invalid(format!(
                "corpus has {} tokens, too small for a {} validation split with seq_len {}",
                ids.len(),
                train.validation_fraction,
                train.seq_len
            )));
        }
        start
    } else {
        ids.len()
    };
    let train_ids = &ids[..validation_start];
    let validation_ids = (train.validation_fraction > 0.0).then_some(&ids[validation_start..]);
    let parameters = model.parameter_count();
    let lora_parameters = model.lora_parameter_count();
    let trainable = model.trainable_variables();
    let trainable_parameters = trainable.iter().map(|var| var.elem_count()).sum();
    if trainable.is_empty() {
        return Err(AiError::Invalid("no trainable parameters".into()));
    }
    let mut optimizer = AdamW::new_lr(trainable, train.learning_rate)?;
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
            let start = rng.random_range(0..=train_ids.len() - train.seq_len - 1);
            let window = &train_ids[start..start + train.seq_len + 1];
            inputs.extend_from_slice(&window[..train.seq_len]);
            targets.extend_from_slice(&window[1..]);
        }
        let input = Tensor::from_vec(inputs, (train.batch_size, train.seq_len), model.device())?;
        let target = Tensor::from_vec(targets, (train.batch_size, train.seq_len), model.device())?;
        let logits = model.forward(&input)?;
        let logits =
            logits.reshape((train.batch_size * train.seq_len, model.config().vocab_size))?;
        let loss = candle_nn::loss::cross_entropy(&logits, &target.flatten_all()?)?;
        let mut grads = loss.backward()?;
        clip_gradients(&mut grads, train.grad_clip)?;
        optimizer.step(&grads)?;
        final_loss = loss.to_scalar::<f32>()?;
        best_train_loss = best_train_loss.min(final_loss);
    }
    let validation = validation_ids
        .map(|ids| evaluate_ids(&model, ids, train.batch_size, train.seq_len))
        .transpose()?;
    model.save(out_dir)?;
    Ok(FinetuneReport {
        steps: train.steps,
        tokens: ids.len(),
        train_tokens: train_ids.len(),
        validation_tokens: validation_ids.map_or(0, <[u32]>::len),
        parameters,
        base_parameters: parameters.saturating_sub(lora_parameters),
        trainable_parameters,
        lora_parameters,
        quantized_bits: model.quantized_bits(),
        final_loss,
        best_train_loss,
        validation_loss: validation.as_ref().map(|report| report.loss),
        validation_perplexity: validation.as_ref().map(|report| report.perplexity),
        resumed: resume,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

pub(crate) fn scheduled_lr(
    base: f64,
    step: usize,
    total: usize,
    warmup: usize,
    min_ratio: f64,
) -> f64 {
    if warmup > 0 && step < warmup {
        return base * (step + 1) as f64 / warmup as f64;
    }
    let decay_steps = total.saturating_sub(warmup).max(1);
    let progress = (step.saturating_sub(warmup) as f64 / decay_steps as f64).min(1.0);
    let cosine = 0.5 * (1.0 + (std::f64::consts::PI * progress).cos());
    base * (min_ratio + (1.0 - min_ratio) * cosine)
}

pub(crate) fn clip_gradients(grads: &mut GradStore, max_norm: f64) -> Result<()> {
    if max_norm <= 0.0 {
        return Ok(());
    }
    let ids: Vec<_> = grads.get_ids().copied().collect();
    let mut norm_sq = 0.0f64;
    for id in &ids {
        if let Some(grad) = grads.get_id(*id) {
            norm_sq += grad.sqr()?.sum_all()?.to_scalar::<f32>()? as f64;
        }
    }
    let norm = norm_sq.sqrt();
    if norm > max_norm {
        let scale = max_norm / norm;
        for id in ids {
            if let Some(grad) = grads.get_id(id) {
                grads.insert_id(id, grad.affine(scale, 0.0)?);
            }
        }
    }
    Ok(())
}

fn evaluate_ids(
    model: &CortexModel,
    ids: &[u32],
    batch_size: usize,
    seq_len: usize,
) -> Result<EvalReport> {
    if batch_size == 0 || seq_len < 2 {
        return Err(AiError::Invalid(
            "evaluation batch_size must be positive and seq_len at least 2".into(),
        ));
    }
    if ids.len() <= seq_len {
        return Err(AiError::Invalid(format!(
            "evaluation corpus has {} tokens, need more than seq_len {}",
            ids.len(),
            seq_len
        )));
    }
    let windows = (ids.len() - 1) / seq_len;
    let mut total_loss = 0.0f64;
    let mut seen = 0usize;
    let mut start = 0usize;
    while start < windows {
        let count = (windows - start).min(batch_size);
        let mut inputs = Vec::with_capacity(count * seq_len);
        for window in start..start + count {
            let offset = window * seq_len;
            let window = &ids[offset..offset + seq_len + 1];
            inputs.extend_from_slice(&window[..seq_len]);
        }
        let input = Tensor::from_vec(inputs, (count, seq_len), model.device())?;
        let loss = model.loss(&input)?;
        total_loss += loss.to_scalar::<f32>()? as f64 * count as f64;
        seen += count;
        start += count;
    }
    let loss = (total_loss / seen as f64) as f32;
    Ok(EvalReport {
        loss,
        perplexity: (loss as f64).exp().min(1e30),
        tokens: seen * seq_len,
        windows: seen,
    })
}

pub fn evaluate_from_dir(
    dir: &Path,
    text: &str,
    batch_size: usize,
    seq_len: usize,
) -> Result<EvalReport> {
    evaluate_from_dir_on(dir, text, batch_size, seq_len, &Device::Cpu)
}

/// Evaluate a Cortex checkpoint on an explicit device.
pub fn evaluate_from_dir_on(
    dir: &Path,
    text: &str,
    batch_size: usize,
    seq_len: usize,
    device: &Device,
) -> Result<EvalReport> {
    if text.trim().is_empty() {
        return Err(AiError::Invalid("evaluation text is empty".into()));
    }
    let model = CortexModel::load_on(dir, device.clone())?;
    let tokenizer = load_tokenizer(&dir.join(TOKENIZER_FILE))?;
    let ids = tokenizer.encode(text, false)?.get_ids().to_vec();
    evaluate_ids(&model, &ids, batch_size, seq_len)
}

pub fn generate_from_dir(dir: &Path, prompt: &str, options: &GenerateOptions) -> Result<String> {
    generate_from_dir_on(dir, prompt, options, &Device::Cpu)
}

/// Generate text from a Cortex checkpoint on an explicit device.
pub fn generate_from_dir_on(
    dir: &Path,
    prompt: &str,
    options: &GenerateOptions,
    device: &Device,
) -> Result<String> {
    if hf_generate::is_causal_lm(dir) {
        return Ok(hf_generate::HfCausalModel::load_on(dir, device.clone())?
            .generate(prompt, options)?
            .text);
    }
    let model = CortexModel::load_on(dir, device.clone())?;
    let tokenizer = load_tokenizer(&dir.join(TOKENIZER_FILE))?;
    model.generate(&tokenizer, prompt, options)
}

pub fn generate_completion_from_dir(
    dir: &Path,
    prompt: &str,
    options: &GenerateOptions,
) -> Result<String> {
    generate_completion_from_dir_on(dir, prompt, options, &Device::Cpu)
}

/// Generate a completion from a Cortex checkpoint on an explicit device.
pub fn generate_completion_from_dir_on(
    dir: &Path,
    prompt: &str,
    options: &GenerateOptions,
    device: &Device,
) -> Result<String> {
    if hf_generate::is_causal_lm(dir) {
        return Ok(hf_generate::HfCausalModel::load_on(dir, device.clone())?
            .generate(prompt, options)?
            .completion);
    }
    let model = CortexModel::load_on(dir, device.clone())?;
    let tokenizer = load_tokenizer(&dir.join(TOKENIZER_FILE))?;
    Ok(model
        .generate_result(&tokenizer, prompt, options)?
        .completion)
}

pub fn tokenize_from_dir(dir: &Path, text: &str) -> Result<Vec<u32>> {
    let tokenizer = load_tokenizer(&dir.join(TOKENIZER_FILE))?;
    Ok(tokenizer.encode(text, false)?.get_ids().to_vec())
}

pub fn describe_model(dir: &Path) -> Result<serde_json::Value> {
    describe_model_on(dir, &Device::Cpu)
}

pub fn describe_model_on(dir: &Path, device: &Device) -> Result<serde_json::Value> {
    let config_text = fs::read_to_string(dir.join(CONFIG_FILE))?;
    let config: serde_json::Value = serde_json::from_str(&config_text)?;
    let model_type = config
        .get("model_type")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("cortex")
        .to_string();
    if hf_generate::is_causal_lm(dir) {
        crate::hf_weights::reject_quantized(&config)?;
        let mut value = config;
        hf_generate::fill_defaults(&mut value);
        let config: candle_transformers::models::llama::LlamaConfig =
            serde_json::from_value(value)?;
        return Ok(serde_json::json!({
            "backend": "hugging-face-causal",
            "config": {
                "model_type": model_type,
                "vocab_size": config.vocab_size,
                "hidden_size": config.hidden_size,
                "num_layers": config.num_hidden_layers,
                "num_heads": config.num_attention_heads,
                "num_key_value_heads": config.num_key_value_heads,
                "intermediate_size": config.intermediate_size,
                "max_seq_len": config.max_position_embeddings,
            },
            "parameters": hf_generate::parameter_count(&config),
            "vocab_size": config.vocab_size,
        }));
    }
    if matches!(
        config.get("model_type").and_then(serde_json::Value::as_str),
        Some("bert" | "xlm-roberta" | "distilbert")
    ) {
        return hf_embedding::describe_config(dir);
    }
    let model = CortexModel::load_on(dir, device.clone())?;
    Ok(serde_json::json!({
        "config": model.config(),
        "parameters": model.parameter_count(),
        "vocab_size": model.config().vocab_size,
        "lora": model.lora_config(),
        "lora_parameters": model.lora_parameter_count(),
        "quantized_bits": model.quantized_bits(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_config() -> ModelConfig {
        ModelConfig {
            vocab_size: 64,
            hidden_size: 32,
            num_layers: 1,
            num_heads: 4,
            max_seq_len: 16,
            intermediate_size: 64,
            layer_norm_eps: 1e-5,
        }
    }

    #[test]
    fn describes_hugging_face_configs_without_loading_weights() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(CONFIG_FILE),
            serde_json::json!({
                "model_type": "llama",
                "vocab_size": 300,
                "hidden_size": 16,
                "intermediate_size": 32,
                "num_hidden_layers": 1,
                "num_attention_heads": 4,
                "num_key_value_heads": 2,
                "max_position_embeddings": 64
            })
            .to_string(),
        )
        .unwrap();
        let report = describe_model_on(dir.path(), &Device::Cpu).unwrap();
        assert_eq!(report["backend"], "hugging-face-causal");
        assert_eq!(report["config"]["num_layers"], 1);
        assert_eq!(report["config"]["max_seq_len"], 64);
    }

    #[test]
    fn stop_sequences_are_removed_from_generated_ids() {
        let mut ids = vec![1, 2, 3, 4];
        assert!(take_stop(&mut ids, &[vec![3, 4]]));
        assert_eq!(ids, vec![1, 2]);
        assert!(!take_stop(&mut ids, &[vec![9]]));
    }

    #[test]
    fn forward_shape_and_loss_backward() {
        let model = CortexModel::new(tiny_config()).unwrap();
        let tokens = Tensor::from_vec(vec![1u32, 2, 3, 4, 5, 6], (2, 3), &Device::Cpu).unwrap();
        let logits = model.forward(&tokens).unwrap();
        assert_eq!(logits.dims(), &[2, 3, 64]);
        let loss = model.loss(&tokens).unwrap();
        assert!(loss.to_scalar::<f32>().unwrap().is_finite());
        let grads = loss.backward().unwrap();
        assert!(grads.get_ids().count() > 0);
    }

    #[test]
    fn lora_adapters_are_small_and_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let lora = LoraConfig {
            rank: 2,
            alpha: 4.0,
            ..LoraConfig::default()
        };
        let model = CortexModel::new_with_lora(tiny_config(), Some(lora)).unwrap();
        assert!(model.lora_parameter_count() > 0);
        assert!(model.lora_parameter_count() < model.parameter_count());
        let tokens = Tensor::from_vec(vec![1u32, 2, 3], (1, 3), &Device::Cpu).unwrap();
        assert_eq!(model.forward(&tokens).unwrap().dims(), &[1, 3, 64]);
        model.save(dir.path()).unwrap();
        assert!(dir.path().join(LORA_FILE).is_file());
        assert!(dir.path().join(LORA_WEIGHTS_FILE).is_file());
        let loaded = CortexModel::load(dir.path()).unwrap();
        assert_eq!(loaded.lora_config().unwrap().rank, 2);
        assert_eq!(loaded.lora_parameter_count(), model.lora_parameter_count());
        assert_eq!(loaded.forward(&tokens).unwrap().dims(), &[1, 3, 64]);
    }

    #[test]
    fn finetune_lora_and_qlora_update_only_adapters() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let out = root.path().join("lora");
        let qout = root.path().join("qlora");
        let text = "Cortex can fine-tune small models. Cairo is in Egypt. ".repeat(20);
        let tokenizer = train_tokenizer_with(
            &text,
            300,
            &TokenizerOptions {
                arabic_normalization: false,
            },
        )
        .unwrap();
        fs::create_dir_all(&source).unwrap();
        tokenizer.save(source.join(TOKENIZER_FILE), true).unwrap();
        let mut config = tiny_config();
        config.vocab_size = tokenizer.get_vocab_size(true);
        let model = CortexModel::new(config).unwrap();
        model.save(&source).unwrap();
        let train = TrainConfig {
            steps: 1,
            batch_size: 2,
            seq_len: 8,
            learning_rate: 1e-3,
            validation_fraction: 0.0,
            ..TrainConfig::default()
        };
        let lora = Some(LoraConfig {
            rank: 2,
            alpha: 4.0,
            ..LoraConfig::default()
        });
        let report = finetune_text(
            &text,
            &source,
            &out,
            &FinetuneConfig {
                train: train.clone(),
                lora: lora.clone(),
                qlora_bits: None,
            },
        )
        .unwrap();
        assert!(report.lora_parameters > 0);
        assert!(report.trainable_parameters < report.parameters);
        assert_eq!(
            report.base_parameters + report.lora_parameters,
            report.parameters
        );
        assert_eq!(
            CortexModel::load(&out).unwrap().lora_config().unwrap().rank,
            2
        );

        let report = finetune_text(
            &text,
            &source,
            &qout,
            &FinetuneConfig {
                train,
                lora,
                qlora_bits: Some(4),
            },
        )
        .unwrap();
        assert_eq!(report.quantized_bits, Some(4));
        assert!(qout.join("model.q4").is_file());
        let loaded = CortexModel::load(&qout).unwrap();
        assert_eq!(loaded.quantized_bits(), Some(4));
        assert!(loaded.lora_config().is_some());
    }

    #[test]
    fn rejects_invalid_config_and_sequence() {
        let mut config = tiny_config();
        config.num_heads = 5;
        assert!(CortexModel::new(config).is_err());
        let model = CortexModel::new(tiny_config()).unwrap();
        let tokens = Tensor::from_vec(vec![1u32; 17], (1, 17), &Device::Cpu).unwrap();
        assert!(model.forward(&tokens).is_err());
    }

    #[test]
    fn arabic_normalization_is_baked_into_the_tokenizer() {
        let tokenizer = train_tokenizer_with(
            "أَهْلاً بِكُمْ ١٢٣",
            300,
            &TokenizerOptions {
                arabic_normalization: true,
            },
        )
        .unwrap();
        let with_marks = tokenizer.encode("أَهْلاً ١٢٣", false).unwrap();
        let without_marks = tokenizer.encode("اهلا 123", false).unwrap();
        assert_eq!(with_marks.get_ids(), without_marks.get_ids());
        assert_eq!(
            tokenizer.decode(with_marks.get_ids(), true).unwrap(),
            "اهلا 123"
        );
    }

    #[test]
    fn tokenizer_roundtrip() {
        let text = "Cortex is an Arabic-first language. مرحبا بالعالم. 🐄";
        let tokenizer = train_tokenizer(text, 300).unwrap();
        let model = serde_json::to_value(&tokenizer).unwrap();
        assert_eq!(model["model"]["byte_fallback"], serde_json::json!(true));
        assert_eq!(model["model"]["unk_token"], serde_json::json!("<unk>"));
        let ids = tokenizer.encode(text, false).unwrap().get_ids().to_vec();
        let decoded = tokenizer.decode(&ids, true).unwrap();
        assert_eq!(decoded, text);
    }

    #[test]
    fn tokenizer_roundtrips_one_million_generated_chars() {
        let alphabet: Vec<char> = "abcXYZ 0123مرحبا🐄🚀\n\t".chars().collect();
        let mut state = 0x1234_5678_9abc_def0u64;
        let mut text = String::with_capacity(1_000_000 * 2);
        for _ in 0..1_000_000 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            text.push(alphabet[(state >> 33) as usize % alphabet.len()]);
        }
        let tokenizer = train_tokenizer(&text, 300).unwrap();
        let ids = tokenizer
            .encode(text.as_str(), false)
            .unwrap()
            .get_ids()
            .to_vec();
        let decoded = tokenizer.decode(&ids, true).unwrap();
        assert_eq!(decoded, text);
    }

    #[test]
    fn rejects_legacy_cortex_tokenizers_with_an_explicit_error() {
        let dir = tempfile::tempdir().unwrap();
        let tokenizer = train_tokenizer("Cairo is the capital of Egypt.", 300).unwrap();
        let path = dir.path().join(TOKENIZER_FILE);
        tokenizer.save(&path, true).unwrap();
        let mut value: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        value["model"]["byte_fallback"] = serde_json::json!(false);
        value["model"]["unk_token"] = serde_json::Value::Null;
        fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();
        fs::write(
            dir.path().join(CONFIG_FILE),
            serde_json::json!({
                "vocab_size": 300,
                "hidden_size": 16,
                "num_layers": 1,
                "num_heads": 2,
                "max_seq_len": 16,
                "intermediate_size": 32,
                "layer_norm_eps": 1e-5
            })
            .to_string(),
        )
        .unwrap();
        let error = load_tokenizer(&path).unwrap_err().to_string();
        assert!(error.contains("older Cortex tokenizer"), "{error}");
        assert!(error.contains("retrain"), "{error}");
    }

    #[test]
    fn training_save_load_and_generate() {
        let dir = tempfile::tempdir().unwrap();
        let text = "the quick brown fox jumps over the lazy dog. ".repeat(40);
        let config = ModelConfig {
            vocab_size: 300,
            hidden_size: 32,
            num_layers: 1,
            num_heads: 4,
            max_seq_len: 16,
            intermediate_size: 64,
            layer_norm_eps: 1e-5,
        };
        let train = TrainConfig {
            steps: 3,
            batch_size: 2,
            seq_len: 8,
            learning_rate: 1e-3,
            seed: 7,
            ..TrainConfig::default()
        };
        let report = train_text(&text, dir.path(), config, &train).unwrap();
        assert_eq!(report.steps, 3);
        assert!(report.final_loss.is_finite());
        assert!(report.validation_loss.is_some());
        assert!(report.validation_perplexity.unwrap() > 1.0);
        let loaded = CortexModel::load(dir.path()).unwrap();
        let tokenizer = load_tokenizer(&dir.path().join(TOKENIZER_FILE)).unwrap();
        assert_eq!(loaded.config().vocab_size, tokenizer.get_vocab_size(true));
        let output = generate_from_dir(
            dir.path(),
            "the quick",
            &GenerateOptions {
                max_new_tokens: 4,
                temperature: 0.7,
                top_k: 10,
                top_p: 0.9,
                seed: 3,
                ..GenerateOptions::default()
            },
        )
        .unwrap();
        assert!(!output.is_empty());
        let generation = loaded
            .generate_result(
                &tokenizer,
                "the quick",
                &GenerateOptions {
                    max_new_tokens: 4,
                    temperature: 0.7,
                    top_k: 10,
                    top_p: 0.9,
                    seed: 3,
                    ..GenerateOptions::default()
                },
            )
            .unwrap();
        assert!((1..=4).contains(&generation.generated_tokens));
        assert!(generation.text.starts_with("the quick"));
        let timed = loaded.generate_result(
            &tokenizer,
            "the quick",
            &GenerateOptions {
                max_new_tokens: 4,
                deadline: Some(Instant::now() - std::time::Duration::from_secs(1)),
                ..GenerateOptions::default()
            },
        );
        assert!(matches!(timed, Err(AiError::Timeout)));
        assert!(generation.completion.len() <= generation.text.len());
        assert_ne!(generation.completion, generation.text);
    }

    #[test]
    fn evaluation_and_resume_are_real() {
        let dir = tempfile::tempdir().unwrap();
        let text = "cortex learns from text. ".repeat(60);
        let config = ModelConfig {
            vocab_size: 300,
            ..tiny_config()
        };
        let train = TrainConfig {
            steps: 2,
            batch_size: 2,
            seq_len: 8,
            learning_rate: 1e-3,
            seed: 11,
            ..TrainConfig::default()
        };
        train_text(&text, dir.path(), config.clone(), &train).unwrap();
        let report = evaluate_from_dir(dir.path(), &text, 2, 8).unwrap();
        assert!(report.loss.is_finite());
        assert!(report.perplexity > 1.0);
        assert!(report.windows > 0);

        let resumed = TrainConfig {
            steps: 1,
            resume: true,
            ..train
        };
        let report = train_text(&text, dir.path(), config, &resumed).unwrap();
        assert!(report.resumed);
        assert!(report.final_loss.is_finite());
    }

    #[test]
    fn learning_rate_schedule_warms_up_and_decays() {
        assert!((scheduled_lr(1.0, 0, 10, 2, 0.1) - 0.5).abs() < 1e-12);
        assert!((scheduled_lr(1.0, 1, 10, 2, 0.1) - 1.0).abs() < 1e-12);
        let last = scheduled_lr(1.0, 9, 10, 2, 0.1);
        assert!((0.1..1.0).contains(&last));
    }

    #[test]
    fn repetition_penalty_lowers_seen_positive_logits() {
        let options = GenerateOptions {
            repetition_penalty: 2.0,
            ..GenerateOptions::default()
        };
        let adjusted = apply_sampling_constraints(&[4.0, 2.0, -2.0], &options, &[0, 2]);
        assert!((adjusted[0] - 2.0).abs() < 1e-6);
        assert!((adjusted[1] - 2.0).abs() < 1e-6);
        assert!((adjusted[2] + 4.0).abs() < 1e-6);
    }

    #[test]
    fn unsupported_hf_architectures_are_named_before_loading() {
        assert!(is_supported_hf_model_type("llama"));
        assert!(is_supported_hf_model_type("bert"));
        assert!(!is_supported_hf_model_type("gpt2"));
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(CONFIG_FILE),
            r#"{"model_type":"gpt2","vocab_size":50257}"#,
        )
        .unwrap();
        match hf_generate::HfCausalModel::load(dir.path()) {
            Ok(_) => panic!("gpt2 must be rejected"),
            Err(error) => assert!(
                error
                    .to_string()
                    .contains("unsupported Hugging Face causal model type 'gpt2'"),
                "{error}"
            ),
        }
    }

    #[test]
    fn no_repeat_ngram_forbids_the_completing_token() {
        let options = GenerateOptions {
            no_repeat_ngram: 2,
            ..GenerateOptions::default()
        };
        let adjusted = apply_sampling_constraints(&[0.0, 0.0, 0.0], &options, &[1, 2, 1]);
        assert_eq!(adjusted[2], f32::NEG_INFINITY);
        assert!(adjusted[0].is_finite());
        assert!(adjusted[1].is_finite());
    }
}
