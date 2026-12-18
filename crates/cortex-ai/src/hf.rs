//! Hugging Face Hub and datasets-server client.
//!
//! The client never downloads a model implicitly. It reads `HF_TOKEN` or
//! `HUGGING_FACE_HUB_TOKEN`, keeps tokens out of URLs and reports HTTP errors
//! without echoing credentials.

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{AiError, Result};

const DEFAULT_ENDPOINT: &str = "https://huggingface.co";
const DEFAULT_DATASETS_ENDPOINT: &str = "https://datasets-server.huggingface.co";
const MAX_JSON_BYTES: u64 = 32 << 20;
const MAX_DOWNLOAD_BYTES: u64 = 20 << 30;
const MAX_ROWS: usize = 1_000_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HfSplit {
    pub dataset: String,
    pub config: String,
    pub split: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct HfRow {
    pub index: u64,
    pub row: Value,
}

#[derive(Clone, Debug, Serialize)]
pub struct DownloadReport {
    pub repo: String,
    pub revision: String,
    pub files: Vec<String>,
    pub skipped: Vec<String>,
    pub bytes: u64,
}

#[derive(Clone, Debug)]
pub struct HfClient {
    endpoint: String,
    datasets_endpoint: String,
    token: Option<String>,
    agent: ureq::Agent,
}

impl Default for HfClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HfClient {
    pub fn new() -> Self {
        let endpoint = env::var("CORTEX_HF_ENDPOINT")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_ENDPOINT.to_string());
        let datasets_endpoint = env::var("CORTEX_HF_DATASETS_ENDPOINT")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_DATASETS_ENDPOINT.to_string());
        let token = env::var("HF_TOKEN")
            .ok()
            .or_else(|| env::var("HUGGING_FACE_HUB_TOKEN").ok())
            .filter(|value| !value.trim().is_empty());
        Self {
            endpoint: endpoint.trim_end_matches('/').to_string(),
            datasets_endpoint: datasets_endpoint.trim_end_matches('/').to_string(),
            token,
            agent: ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(20))
                .timeout_read(Duration::from_secs(120))
                .timeout_write(Duration::from_secs(120))
                .build(),
        }
    }

    pub fn with_token(mut self, token: Option<String>) -> Self {
        self.token = token.filter(|value| !value.trim().is_empty());
        self
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub fn has_token(&self) -> bool {
        self.token.is_some()
    }

    fn get_json(&self, url: &str) -> Result<Value> {
        let mut request = self.agent.get(url).set(
            "User-Agent",
            "cortex-ai/4.0 (+https://github.com/yk445kauod-coder/charcoal-lang)",
        );
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let response = request.call().map_err(http_error)?;
        let mut body = String::new();
        response
            .into_reader()
            .take(MAX_JSON_BYTES)
            .read_to_string(&mut body)
            .map_err(|error| {
                AiError::Http(format!("Hugging Face response read failed: {error}"))
            })?;
        if body.len() as u64 >= MAX_JSON_BYTES {
            return Err(AiError::Http(
                "Hugging Face response is larger than the JSON limit".into(),
            ));
        }
        serde_json::from_str(&body)
            .map_err(|error| AiError::Http(format!("invalid Hugging Face JSON: {error}")))
    }

    pub fn splits(&self, dataset: &str) -> Result<Vec<HfSplit>> {
        if dataset.trim().is_empty() {
            return Err(AiError::Invalid("dataset name is empty".into()));
        }
        let url = format!(
            "{}/splits?dataset={}",
            self.datasets_endpoint,
            encode(dataset)
        );
        let value = self.get_json(&url)?;
        let splits = value
            .get("splits")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                AiError::Http("Hugging Face splits response has no splits array".into())
            })?;
        let mut result = Vec::with_capacity(splits.len());
        for split in splits {
            result.push(HfSplit {
                dataset: split
                    .get("dataset")
                    .and_then(Value::as_str)
                    .unwrap_or(dataset)
                    .to_string(),
                config: split
                    .get("config")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AiError::Http("split has no config".into()))?
                    .to_string(),
                split: split
                    .get("split")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AiError::Http("split has no split name".into()))?
                    .to_string(),
            });
        }
        Ok(result)
    }

    pub fn rows(
        &self,
        dataset: &str,
        config: &str,
        split: &str,
        offset: usize,
        length: usize,
    ) -> Result<Vec<HfRow>> {
        if length == 0 || length > 100 {
            return Err(AiError::Invalid(
                "Hugging Face rows length must be in 1..=100".into(),
            ));
        }
        let url = format!(
            "{}/rows?dataset={}&config={}&split={}&offset={}&length={}",
            self.datasets_endpoint,
            encode(dataset),
            encode(config),
            encode(split),
            offset,
            length
        );
        let value = self.get_json(&url)?;
        let rows = value
            .get("rows")
            .and_then(Value::as_array)
            .ok_or_else(|| AiError::Http("Hugging Face rows response has no rows array".into()))?;
        let mut result = Vec::with_capacity(rows.len());
        for row in rows {
            let index = row
                .get("row_idx")
                .and_then(Value::as_u64)
                .unwrap_or(result.len() as u64);
            let content = row
                .get("row")
                .cloned()
                .ok_or_else(|| AiError::Http("Hugging Face row has no row object".into()))?;
            result.push(HfRow {
                index,
                row: content,
            });
        }
        Ok(result)
    }

    pub fn dataset_rows(
        &self,
        dataset: &str,
        config: &str,
        split: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<HfRow>> {
        if limit == 0 || limit > MAX_ROWS {
            return Err(AiError::Invalid(format!(
                "dataset row limit must be in 1..={MAX_ROWS}"
            )));
        }
        let mut rows = Vec::with_capacity(limit);
        let mut cursor = offset;
        while rows.len() < limit {
            let page = (limit - rows.len()).min(100);
            let page_rows = self.rows(dataset, config, split, cursor, page)?;
            if page_rows.is_empty() {
                break;
            }
            let received = page_rows.len();
            rows.extend(page_rows);
            cursor += received;
            if received < page {
                break;
            }
        }
        Ok(rows)
    }

    pub fn dataset_text(
        &self,
        dataset: &str,
        config: &str,
        split: &str,
        text_column: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<String>> {
        let rows = self.dataset_rows(dataset, config, split, offset, limit)?;
        let mut texts = Vec::with_capacity(rows.len());
        for row in rows {
            let text = row
                .row
                .get(text_column)
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    AiError::Invalid(format!(
                        "dataset row {} has no string column '{text_column}'",
                        row.index
                    ))
                })?;
            if !text.trim().is_empty() {
                texts.push(text.to_string());
            }
        }
        if texts.is_empty() {
            return Err(AiError::Invalid(
                "dataset produced no non-empty text rows".into(),
            ));
        }
        Ok(texts)
    }

    pub fn dataset_jsonl(
        &self,
        dataset: &str,
        config: &str,
        split: &str,
        text_column: &str,
        offset: usize,
        limit: usize,
    ) -> Result<String> {
        let texts = self.dataset_text(dataset, config, split, text_column, offset, limit)?;
        let mut output = String::new();
        for text in texts {
            output.push_str(&serde_json::to_string(
                &serde_json::json!({ "text": text }),
            )?);
            output.push('\n');
        }
        Ok(output)
    }

    pub fn dataset_pairs(
        &self,
        dataset: &str,
        config: &str,
        split: &str,
        columns: (&str, &str),
        offset: usize,
        limit: usize,
    ) -> Result<String> {
        let rows = self.dataset_rows(dataset, config, split, offset, limit)?;
        let mut output = String::new();
        let mut pairs = 0usize;
        for row in rows {
            let query = row.row.get(columns.0).and_then(Value::as_str);
            let positive = row.row.get(columns.1).and_then(Value::as_str);
            if let (Some(query), Some(positive)) = (query, positive) {
                if query.trim().is_empty() || positive.trim().is_empty() {
                    continue;
                }
                output.push_str(&serde_json::to_string(&serde_json::json!({
                    "query": query,
                    "positive": positive,
                }))?);
                output.push('\n');
                pairs += 1;
            }
        }
        if pairs == 0 {
            return Err(AiError::Invalid(format!(
                "dataset produced no non-empty '{}'/'{}' pairs",
                columns.0, columns.1
            )));
        }
        Ok(output)
    }

    pub fn model_files(&self, repo: &str, revision: &str) -> Result<Vec<String>> {
        if repo.trim().is_empty() {
            return Err(AiError::Invalid("model repo is empty".into()));
        }
        let url = format!(
            "{}/api/models/{}?revision={}",
            self.endpoint,
            encode_path(repo),
            encode(revision)
        );
        let value = self.get_json(&url)?;
        let siblings = value
            .get("siblings")
            .and_then(Value::as_array)
            .ok_or_else(|| AiError::Http("Hugging Face model response has no siblings".into()))?;
        let mut files = Vec::new();
        for sibling in siblings {
            if let Some(name) = sibling.get("rfilename").and_then(Value::as_str)
                && safe_relative_path(name).is_some()
            {
                files.push(name.to_string());
            }
        }
        Ok(files)
    }

    /// Reads `config.json` without downloading weights, so callers can reject
    /// an unsupported architecture before a multi-hundred-megabyte transfer.
    pub fn model_config(&self, repo: &str, revision: &str) -> Result<Value> {
        if repo.trim().is_empty() {
            return Err(AiError::Invalid("model repo is empty".into()));
        }
        let url = format!(
            "{}/{}/resolve/{}/config.json",
            self.endpoint,
            encode_path(repo),
            encode(revision)
        );
        self.get_json(&url)
    }

    pub fn download_model(
        &self,
        repo: &str,
        revision: &str,
        out: &Path,
        requested: &[String],
        force: bool,
        max_bytes: u64,
    ) -> Result<DownloadReport> {
        if repo.trim().is_empty() {
            return Err(AiError::Invalid("model repo is empty".into()));
        }
        if max_bytes == 0 || max_bytes > MAX_DOWNLOAD_BYTES {
            return Err(AiError::Invalid(format!(
                "download limit must be in 1..={MAX_DOWNLOAD_BYTES}"
            )));
        }
        let available = self.model_files(repo, revision)?;
        let selected: Vec<String> = if requested.is_empty() {
            let has_safetensors = available.iter().any(|name| {
                name.ends_with(".safetensors") || name == "model.safetensors.index.json"
            });
            available
                .iter()
                .filter(|name| default_model_file(name))
                .filter(|name| {
                    !has_safetensors
                        || (!name.ends_with(".bin") && !name.ends_with(".bin.index.json"))
                })
                .cloned()
                .collect()
        } else {
            for name in requested {
                if safe_relative_path(name).is_none() {
                    return Err(AiError::Invalid(format!("unsafe model file path '{name}'")));
                }
                if !available.iter().any(|candidate| candidate == name) {
                    return Err(AiError::Invalid(format!("model repo has no file '{name}'")));
                }
            }
            requested.to_vec()
        };
        if selected.is_empty() {
            return Err(AiError::Invalid(
                "model repo has no default Cortex-loadable files; pass --file".into(),
            ));
        }
        fs::create_dir_all(out)?;
        let mut downloaded = Vec::new();
        let mut skipped = Vec::new();
        let mut total = 0u64;
        for name in selected {
            let relative = safe_relative_path(&name)
                .ok_or_else(|| AiError::Invalid(format!("unsafe model file path '{name}'")))?;
            let destination = out.join(&relative);
            if destination.exists() && !force {
                skipped.push(name);
                continue;
            }
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent)?;
            }
            let url = format!(
                "{}/{}/resolve/{}/{}",
                self.endpoint,
                encode_path(repo),
                encode(revision),
                encode_path(&name)
            );
            let bytes = self.download_file(&url, &destination, max_bytes.saturating_sub(total))?;
            total += bytes;
            downloaded.push(name);
            if total > max_bytes {
                return Err(AiError::Invalid(format!(
                    "download exceeded the {max_bytes} byte limit"
                )));
            }
        }
        Ok(DownloadReport {
            repo: repo.to_string(),
            revision: revision.to_string(),
            files: downloaded,
            skipped,
            bytes: total,
        })
    }

    fn download_file(&self, url: &str, destination: &Path, remaining: u64) -> Result<u64> {
        let mut request = self.agent.get(url).set(
            "User-Agent",
            "cortex-ai/4.0 (+https://github.com/yk445kauod-coder/charcoal-lang)",
        );
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let response = request.call().map_err(http_error)?;
        if let Some(length) = response.header("content-length")
            && let Ok(length) = length.parse::<u64>()
            && length > remaining
        {
            return Err(AiError::Invalid(format!(
                "file is {length} bytes but only {remaining} bytes remain in the limit"
            )));
        }
        let temporary = destination.with_file_name(format!(
            ".{}.part",
            destination
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("download")
        ));
        let mut file = fs::File::create(&temporary)?;
        let mut reader = response.into_reader().take(remaining.saturating_add(1));
        let copied = std::io::copy(&mut reader, &mut file)
            .map_err(|error| AiError::Http(format!("download failed: {error}")))?;
        file.flush()?;
        drop(file);
        if copied > remaining {
            let _ = fs::remove_file(&temporary);
            return Err(AiError::Invalid(
                "download exceeded the configured byte limit".into(),
            ));
        }
        fs::rename(&temporary, destination)?;
        Ok(copied)
    }
}

fn http_error(error: ureq::Error) -> AiError {
    match error {
        ureq::Error::Status(status, response) => {
            let message = response.into_string().unwrap_or_default();
            let message = message.chars().take(300).collect::<String>();
            AiError::Http(format!("Hugging Face HTTP {status}: {message}"))
        }
        ureq::Error::Transport(error) => {
            AiError::Http(format!("Hugging Face transport error: {error}"))
        }
    }
}

fn encode(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                output.push(byte as char)
            }
            _ => output.push_str(&format!("%{byte:02X}")),
        }
    }
    output
}

fn encode_path(value: &str) -> String {
    value.split('/').map(encode).collect::<Vec<_>>().join("/")
}

pub fn safe_relative_path(value: &str) -> Option<PathBuf> {
    if value.is_empty() || value.starts_with('/') || value.contains('\\') {
        return None;
    }
    let path = Path::new(value);
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => result.push(part),
            _ => return None,
        }
    }
    if result.as_os_str().is_empty() {
        None
    } else {
        Some(result)
    }
}

fn default_model_file(name: &str) -> bool {
    matches!(
        name,
        "config.json"
            | "tokenizer.json"
            | "tokenizer_config.json"
            | "special_tokens_map.json"
            | "generation_config.json"
            | "model.safetensors.index.json"
            | "pytorch_model.bin"
            | "pytorch_model.bin.index.json"
    ) || name.ends_with(".safetensors")
        || name.ends_with(".safetensors.index.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_query_values() {
        assert_eq!(encode("org/dataset name"), "org%2Fdataset%20name");
        assert_eq!(encode_path("a/b c"), "a/b%20c");
    }

    #[test]
    fn rejects_unsafe_model_paths() {
        assert!(safe_relative_path("../secret").is_none());
        assert!(safe_relative_path("/absolute").is_none());
        assert!(safe_relative_path("a\\b").is_none());
        assert_eq!(
            safe_relative_path("weights/model.safetensors").unwrap(),
            PathBuf::from("weights/model.safetensors")
        );
    }

    #[test]
    fn splits_send_the_token_and_parse_the_response() {
        use std::net::TcpListener;
        use std::thread;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0u8; 4096];
            let read = stream.read(&mut buffer).unwrap();
            let request = String::from_utf8_lossy(&buffer[..read]).into_owned();
            let body = r#"{"splits":[{"dataset":"org/data","config":"default","split":"train"}]}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
            request
        });
        let client = HfClient {
            endpoint: format!("http://{address}"),
            datasets_endpoint: format!("http://{address}"),
            token: Some("secret".into()),
            agent: ureq::AgentBuilder::new().build(),
        };
        let splits = client.splits("org/data").unwrap();
        assert_eq!(splits.len(), 1);
        assert_eq!(splits[0].config, "default");
        assert_eq!(splits[0].split, "train");
        let request = server.join().unwrap();
        assert!(
            request.starts_with("GET /splits?dataset=org%2Fdata "),
            "{request}"
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer secret"),
            "{request}"
        );
    }

    #[test]
    fn selects_expected_default_files() {
        assert!(default_model_file("config.json"));
        assert!(default_model_file("model-00001-of-00002.safetensors"));
        assert!(!default_model_file("README.md"));
    }
}
