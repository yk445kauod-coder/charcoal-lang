//! Prompt templates and output cleanup for the local chat loop.

use std::path::Path;

use crate::{Result, TOKENIZER_FILE, Tokenizer, load_tokenizer};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChatTemplate {
    Simple,
    ChatMl,
    Llama2,
}

impl ChatTemplate {
    pub fn parse(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "simple" | "cortex" => Ok(Self::Simple),
            "chatml" | "im_start" => Ok(Self::ChatMl),
            "llama2" | "llama-2" => Ok(Self::Llama2),
            "auto" => Ok(Self::Simple),
            other => Err(crate::AiError::Invalid(format!(
                "unknown chat template {other}; use auto, simple, chatml or llama2"
            ))),
        }
    }

    /// Prefer ChatML when the tokenizer has its control tokens; otherwise use
    /// the simple Cortex instruction markers.
    pub fn detect(dir: &Path) -> Self {
        let Ok(tokenizer) = load_tokenizer(&dir.join(TOKENIZER_FILE)) else {
            return Self::Simple;
        };
        if tokenizer.token_to_id("<|im_start|>").is_some() {
            Self::ChatMl
        } else {
            Self::Simple
        }
    }
}

pub fn format_prompt(
    history: &[(String, String)],
    system: Option<&str>,
    template: ChatTemplate,
) -> String {
    match template {
        ChatTemplate::Simple => {
            let mut prompt = String::new();
            if let Some(system) = system {
                prompt.push_str("<|system|>\n");
                prompt.push_str(system.trim());
                prompt.push('\n');
            }
            for (role, content) in history {
                prompt.push_str("<|");
                prompt.push_str(role);
                prompt.push_str("|>\n");
                prompt.push_str(content.trim());
                prompt.push('\n');
            }
            prompt.push_str("<|assistant|>\n");
            prompt
        }
        ChatTemplate::ChatMl => {
            let mut prompt = String::new();
            if let Some(system) = system {
                prompt.push_str("<|im_start|>system\n");
                prompt.push_str(system.trim());
                prompt.push_str("<|im_end|>\n");
            }
            for (role, content) in history {
                prompt.push_str("<|im_start|>");
                prompt.push_str(role);
                prompt.push('\n');
                prompt.push_str(content.trim());
                prompt.push_str("<|im_end|>\n");
            }
            prompt.push_str("<|im_start|>assistant\n");
            prompt
        }
        ChatTemplate::Llama2 => {
            let mut prompt = String::new();
            if let Some(system) = system {
                prompt.push_str("<<SYS>>\n");
                prompt.push_str(system.trim());
                prompt.push_str("\n<</SYS>>\n\n");
            }
            for (role, content) in history {
                if role == "user" {
                    prompt.push_str("[INST] ");
                    prompt.push_str(content.trim());
                    prompt.push_str(" [/INST]");
                } else {
                    prompt.push(' ');
                    prompt.push_str(content.trim());
                    prompt.push_str(" </s><s>");
                }
            }
            prompt
        }
    }
}

pub fn trim_completion(text: &str) -> String {
    let stops = [
        "<|end|>",
        "<|im_end|>",
        "<|user|>",
        "<|system|>",
        "<|assistant|>",
        "</s>",
        "[INST]",
        "\nUser:",
        "\n### Instruction:",
    ];
    let mut end = text.len();
    for stop in stops {
        if let Some(position) = text.find(stop) {
            end = end.min(position);
        }
    }
    text[..end].trim().to_string()
}

pub fn tokenizer_for(dir: &Path) -> Result<Tokenizer> {
    load_tokenizer(&dir.join(TOKENIZER_FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_simple_and_chatml_prompts() {
        let history = vec![("user".into(), "Hi".into())];
        let simple = format_prompt(&history, Some("Be brief"), ChatTemplate::Simple);
        assert!(simple.contains("<|system|>\nBe brief"));
        assert!(simple.ends_with("<|assistant|>\n"));
        let chatml = format_prompt(&history, None, ChatTemplate::ChatMl);
        assert!(chatml.contains("<|im_start|>user\nHi<|im_end|>"));
        assert!(chatml.ends_with("<|im_start|>assistant\n"));
    }

    #[test]
    fn trims_chat_control_tokens() {
        assert_eq!(trim_completion("hello<|im_end|>ignored"), "hello");
        assert_eq!(trim_completion("  answer  </s>"), "answer");
    }
}
