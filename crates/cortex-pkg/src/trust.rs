//! Independent, user-level trust root for registry and package signatures.
//!
//! Project manifests can carry `trusted_keys`, but a package that ships its own
//! manifest must not be able to choose the keys that verify it. This store is
//! kept outside the project (or supplied through `CORTEX_TRUSTED_KEYS` /
//! `CORTEX_TRUSTED_KEYS_FILE`) and takes precedence when it has keys.

use std::env;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum TrustStoreError {
    Io { path: PathBuf, source: io::Error },
    InvalidKey { line: usize, key: String },
}

impl fmt::Display for TrustStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::InvalidKey { line, key } => write!(
                formatter,
                "line {line}: trusted key '{key}' must be 64 hex characters"
            ),
        }
    }
}

impl std::error::Error for TrustStoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::InvalidKey { .. } => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustStore {
    path: PathBuf,
    keys: Vec<String>,
}

impl TrustStore {
    pub fn default_path() -> PathBuf {
        if let Some(path) = env::var_os("CORTEX_TRUSTED_KEYS_FILE") {
            return PathBuf::from(path);
        }
        let base = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .or_else(|| env::var_os("APPDATA").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("cortex").join("trusted-keys.txt")
    }

    pub fn load(path: &Path) -> Result<Self, TrustStoreError> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(source) => {
                return Err(TrustStoreError::Io {
                    path: path.to_path_buf(),
                    source,
                });
            }
        };
        Ok(Self {
            path: path.to_path_buf(),
            keys: parse_keys(&text)?,
        })
    }

    pub fn load_default() -> Result<Self, TrustStoreError> {
        Self::load(&Self::default_path())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn keys(&self) -> &[String] {
        &self.keys
    }

    /// Adds a key. Returns `true` when the store changed.
    pub fn add(&mut self, key: &str) -> Result<bool, TrustStoreError> {
        let key = normalize_key(key).ok_or_else(|| TrustStoreError::InvalidKey {
            line: 0,
            key: key.trim().to_string(),
        })?;
        if self.keys.contains(&key) {
            return Ok(false);
        }
        self.keys.push(key);
        Ok(true)
    }

    /// Removes a key. Returns `true` when the store changed.
    pub fn remove(&mut self, key: &str) -> bool {
        let Some(key) = normalize_key(key) else {
            return false;
        };
        let before = self.keys.len();
        self.keys.retain(|item| item != &key);
        self.keys.len() != before
    }

    pub fn save(&self) -> Result<(), TrustStoreError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|source| TrustStoreError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let mut text = String::from("# Cortex trusted package-signing keys (Ed25519 hex)\n");
        for key in &self.keys {
            text.push_str(key);
            text.push('\n');
        }
        fs::write(&self.path, text).map_err(|source| TrustStoreError::Io {
            path: self.path.clone(),
            source,
        })
    }
}

/// Parses one or more hex keys from comments, blank lines, whitespace, or commas.
pub fn parse_keys(text: &str) -> Result<Vec<String>, TrustStoreError> {
    let mut keys = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        for token in line.split(|character: char| character == ',' || character.is_whitespace()) {
            if token.is_empty() {
                continue;
            }
            let key = normalize_key(token).ok_or_else(|| TrustStoreError::InvalidKey {
                line: index + 1,
                key: token.to_string(),
            })?;
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    Ok(keys)
}

pub fn normalize_key(key: &str) -> Option<String> {
    let key = key.trim().to_ascii_lowercase();
    if key.len() == 64 && key.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Some(key)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const KEY: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    #[test]
    fn parses_comments_whitespace_and_commas() {
        let keys = parse_keys(&format!(
            "# header\n{KEY}\n\n{KEY},{}\n",
            KEY.to_uppercase()
        ))
        .unwrap();
        assert_eq!(keys, vec![KEY.to_string()]);
    }

    #[test]
    fn rejects_invalid_keys_with_line_numbers() {
        let error = parse_keys("abc\n").unwrap_err();
        assert!(error.to_string().contains("line 1"));
    }

    #[test]
    fn store_round_trips_and_deduplicates() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/trusted-keys.txt");
        let mut store = TrustStore::load(&path).unwrap();
        assert!(store.add(KEY).unwrap());
        assert!(!store.add(KEY).unwrap());
        store.save().unwrap();

        let loaded = TrustStore::load(&path).unwrap();
        assert_eq!(loaded.keys(), &[KEY.to_string()]);
        let mut loaded = loaded;
        assert!(loaded.remove(KEY));
        assert!(!loaded.remove(KEY));
    }

    #[test]
    fn missing_file_is_an_empty_store() {
        let dir = tempfile::tempdir().unwrap();
        let store = TrustStore::load(&dir.path().join("missing.txt")).unwrap();
        assert!(store.keys().is_empty());
    }

    #[test]
    fn invalid_saved_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("trusted-keys.txt");
        fs::write(&path, "not-a-key\n").unwrap();
        assert!(TrustStore::load(&path).is_err());
    }
}
