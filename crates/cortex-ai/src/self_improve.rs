//! Build local instruction data and run a self-training cycle.

use std::path::Path;

use serde::Serialize;

use crate::rag::collect_documents;
use crate::{
    AiError, FinetuneConfig, HfFinetuneReport, LoraConfig, Result, TrainConfig, finetune_hf,
    finetune_text, hf_generate,
};

#[derive(Clone, Debug)]
pub struct SelfImproveConfig {
    pub train: TrainConfig,
    pub lora: Option<LoraConfig>,
    pub qlora_bits: Option<u8>,
    pub max_examples: usize,
    pub iterations: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct SelfImproveReport {
    pub examples: usize,
    pub iterations: usize,
    pub parameters: usize,
    pub trainable_parameters: usize,
    pub final_loss: f32,
    pub best_train_loss: f32,
    pub quantized_bits: Option<u8>,
}

/// Turn local documentation into instruction/response pairs without an
/// external model or data pipeline.
pub fn build_self_training_text(docs: &Path, max_examples: usize) -> Result<String> {
    let documents = collect_documents(docs)?;
    let mut examples = Vec::new();
    for document in documents {
        let source = document.source.replace('\\', "/");
        for paragraph in document.text.split("\n\n") {
            let paragraph = paragraph.trim();
            if paragraph.len() < 80 {
                continue;
            }
            let sentences: Vec<&str> = paragraph
                .split_inclusive(['.', '!', '?'])
                .map(str::trim)
                .filter(|sentence| sentence.len() >= 24)
                .collect();
            let Some(sentence) = sentences.first() else {
                continue;
            };
            let words: Vec<&str> = sentence.split_whitespace().take(8).collect();
            let topic = words.join(" ");
            let answer: String = paragraph.chars().take(800).collect();
            examples.push(format!(
                "### Instruction:\nExplain this passage from {source}:\n{sentence}\n### Response:\n{answer}\n"
            ));
            if examples.len() >= max_examples {
                break;
            }
            examples.push(format!(
                "### Instruction:\nWhat does the documentation say about {topic}?\n### Response:\n{sentence}\n"
            ));
            if examples.len() >= max_examples {
                break;
            }
        }
        if examples.len() >= max_examples {
            break;
        }
    }
    if examples.is_empty() {
        return Err(AiError::Invalid(format!(
            "{} produced no self-training examples",
            docs.display()
        )));
    }
    Ok(examples.join("\n"))
}

pub fn self_improve(
    model_dir: &Path,
    docs: &Path,
    out_dir: &Path,
    config: &SelfImproveConfig,
) -> Result<SelfImproveReport> {
    if config.iterations == 0 {
        return Err(AiError::Invalid("iterations must be positive".into()));
    }
    let text = build_self_training_text(docs, config.max_examples)?;
    let examples = text.matches("### Instruction:").count();
    let mut last: Option<SelfImproveReport> = None;
    for iteration in 0..config.iterations {
        let mut train = config.train.clone();
        train.resume = iteration > 0;
        let source = if iteration == 0 { model_dir } else { out_dir };
        if hf_generate::is_causal_lm(model_dir) {
            let report: HfFinetuneReport = finetune_hf(&text, source, out_dir, &train)?;
            last = Some(SelfImproveReport {
                examples,
                iterations: iteration + 1,
                parameters: report.parameters,
                trainable_parameters: report.parameters,
                final_loss: report.final_loss,
                best_train_loss: report.best_train_loss,
                quantized_bits: None,
            });
        } else {
            let report = finetune_text(
                &text,
                source,
                out_dir,
                &FinetuneConfig {
                    train,
                    lora: config.lora.clone(),
                    qlora_bits: config.qlora_bits,
                },
            )?;
            last = Some(SelfImproveReport {
                examples,
                iterations: iteration + 1,
                parameters: report.parameters,
                trainable_parameters: report.trainable_parameters,
                final_loss: report.final_loss,
                best_train_loss: report.best_train_loss,
                quantized_bits: report.quantized_bits,
            });
        }
    }
    last.ok_or_else(|| AiError::Invalid("self-improvement did not run".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn builds_examples_from_local_docs() {
        let root = tempfile::tempdir().unwrap();
        fs::write(
            root.path().join("guide.md"),
            "Cortex is a language runtime. It trains and serves small models. ".repeat(10),
        )
        .unwrap();
        let text = build_self_training_text(root.path(), 4).unwrap();
        assert!(text.contains("### Instruction:"));
        assert!(text.contains("### Response:"));
        assert!(text.matches("### Instruction:").count() <= 4);
    }
}
