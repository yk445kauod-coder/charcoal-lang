//! Dataset formatting helpers for instruction tuning and chat fine-tuning.

use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::{AiError, Result};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DataFormat {
    Text,
    Instruction,
    Chat,
}

impl DataFormat {
    pub fn parse(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "text" | "plain" => Ok(Self::Text),
            "instruction" | "instruct" | "alpaca" => Ok(Self::Instruction),
            "chat" | "messages" | "sharegpt" => Ok(Self::Chat),
            other => Err(AiError::Invalid(format!(
                "unknown data format {other}; use text, instruction or chat"
            ))),
        }
    }
}

/// Read a UTF-8 corpus or a JSONL instruction/chat file into training text.
pub fn read_finetune_text(path: &Path, format: DataFormat) -> Result<String> {
    let raw = fs::read_to_string(path)?;
    if format == DataFormat::Text {
        if path.extension().is_some_and(|ext| ext == "jsonl") {
            let mut rows = Vec::new();
            for (index, line) in raw.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let value: Value = serde_json::from_str(line).map_err(|error| {
                    AiError::Invalid(format!("{}:{}: {error}", path.display(), index + 1))
                })?;
                if let Some(text) = ["text", "content", "document"]
                    .iter()
                    .find_map(|key| value.get(*key).and_then(Value::as_str))
                {
                    rows.push(text.to_string());
                } else {
                    return Err(AiError::Invalid(format!(
                        "{}:{}: expected a text, content or document field",
                        path.display(),
                        index + 1
                    )));
                }
            }
            if rows.is_empty() {
                return Err(AiError::Invalid(format!(
                    "{} contains no text rows",
                    path.display()
                )));
            }
            return Ok(rows.join("\n\n"));
        }
        return Ok(raw);
    }

    let mut examples = Vec::new();
    for (index, line) in raw.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let value: Value = serde_json::from_str(line).map_err(|error| {
            AiError::Invalid(format!("{}:{}: {error}", path.display(), index + 1))
        })?;
        let example = match format {
            DataFormat::Instruction => instruction_example(&value).ok_or_else(|| {
                AiError::Invalid(format!(
                    "{}:{}: instruction rows need instruction/output or prompt/response",
                    path.display(),
                    index + 1
                ))
            })?,
            DataFormat::Chat => chat_example(&value).ok_or_else(|| {
                AiError::Invalid(format!(
                    "{}:{}: chat rows need a non-empty messages array",
                    path.display(),
                    index + 1
                ))
            })?,
            DataFormat::Text => unreachable!(),
        };
        examples.push(example);
    }
    if examples.is_empty() {
        return Err(AiError::Invalid(format!(
            "{} contains no training rows",
            path.display()
        )));
    }
    Ok(examples.join("\n"))
}

fn instruction_example(value: &Value) -> Option<String> {
    if let Some(messages) = value.get("messages").and_then(Value::as_array) {
        return chat_example(&Value::Array(messages.clone()));
    }
    let instruction = value.get("instruction").and_then(Value::as_str)?;
    let input = value
        .get("input")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let output = value
        .get("output")
        .and_then(Value::as_str)
        .or_else(|| value.get("response").and_then(Value::as_str))?;
    let mut text = String::from("### Instruction:\n");
    text.push_str(instruction.trim());
    if !input.trim().is_empty() {
        text.push_str("\n### Input:\n");
        text.push_str(input.trim());
    }
    text.push_str("\n### Response:\n");
    text.push_str(output.trim());
    text.push('\n');
    Some(text)
}

fn chat_example(value: &Value) -> Option<String> {
    let messages = value.get("messages")?.as_array()?;
    if messages.is_empty() {
        return None;
    }
    let mut text = String::new();
    for message in messages {
        let role = message.get("role").and_then(Value::as_str)?;
        let content = message.get("content").and_then(Value::as_str)?;
        text.push_str("<|");
        text.push_str(role.trim());
        text.push_str("|>\n");
        text.push_str(content.trim());
        text.push('\n');
    }
    text.push_str("<|end|>\n");
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_instruction_and_chat_rows() {
        let root = tempfile::tempdir().unwrap();
        let instruction = root.path().join("instructions.jsonl");
        fs::write(
            &instruction,
            "{\"instruction\":\"Say hi\",\"input\":\"Cairo\",\"output\":\"Hi Cairo\"}\n",
        )
        .unwrap();
        let text = read_finetune_text(&instruction, DataFormat::Instruction).unwrap();
        assert!(text.contains("### Instruction:\nSay hi"));
        assert!(text.contains("### Input:\nCairo"));
        assert!(text.contains("### Response:\nHi Cairo"));

        let chat = root.path().join("chat.jsonl");
        fs::write(
            &chat,
            "{\"messages\":[{\"role\":\"user\",\"content\":\"Hi\"},{\"role\":\"assistant\",\"content\":\"Hello\"}]}\n",
        )
        .unwrap();
        let text = read_finetune_text(&chat, DataFormat::Chat).unwrap();
        assert!(text.contains("<|user|>\nHi"));
        assert!(text.contains("<|assistant|>\nHello"));
        assert!(text.ends_with("<|end|>\n"));
    }
}
