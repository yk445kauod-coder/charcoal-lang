//! Remote package registry index and download client.

use std::io::Read;
use std::time::Duration;

use serde::Deserialize;

use crate::PackageError;

const MAX_PACKAGE_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize)]
pub struct RegistryIndex {
    pub format: u32,
    pub packages: Vec<RegistryEntry>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct RegistryEntry {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    pub checksum: String,
    pub url: String,
    #[serde(default)]
    pub yanked: bool,
}

impl RegistryIndex {
    pub fn select(
        &self,
        name: &str,
        version: Option<&str>,
    ) -> Result<&RegistryEntry, PackageError> {
        if self.format != 1 {
            return Err(PackageError::RegistryFormat(self.format));
        }
        let candidates: Vec<_> = self
            .packages
            .iter()
            .filter(|entry| entry.name == name && !entry.yanked)
            .filter(|entry| version.is_none_or(|version| entry.version == version))
            .collect();
        let Some(entry) = candidates
            .into_iter()
            .max_by_key(|entry| parse_version(&entry.version))
        else {
            return Err(match version {
                Some(version) => PackageError::RegistryVersionNotFound {
                    name: name.into(),
                    version: version.into(),
                },
                None => PackageError::RegistryPackageNotFound(name.into()),
            });
        };
        if !crate::is_semver(&entry.version) {
            return Err(PackageError::RegistryInvalid(format!(
                "package '{}' has invalid version '{}'",
                entry.name, entry.version
            )));
        }
        Ok(entry)
    }
}

pub fn fetch_index(base: &str) -> Result<RegistryIndex, PackageError> {
    let bytes = download(base)?;
    let index: RegistryIndex = serde_json::from_slice(&bytes)
        .map_err(|error| PackageError::RegistryInvalid(error.to_string()))?;
    Ok(index)
}

pub fn download(url: &str) -> Result<Vec<u8>, PackageError> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .build();
    let response = agent
        .get(url)
        .call()
        .map_err(|error| PackageError::RegistryInvalid(format!("{url}: {error}")))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_PACKAGE_BYTES)
        .read_to_end(&mut bytes)
        .map_err(PackageError::Io)?;
    if bytes.is_empty() {
        return Err(PackageError::RegistryInvalid(format!(
            "{url}: empty response"
        )));
    }
    if bytes.len() as u64 >= MAX_PACKAGE_BYTES {
        return Err(PackageError::RegistryInvalid(format!(
            "{url}: response is too large"
        )));
    }
    Ok(bytes)
}

pub fn resolve_url(base: &str, url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        return url.to_string();
    }
    let directory = if base.ends_with('/') {
        base
    } else {
        base.rsplit_once('/')
            .map(|(directory, _)| directory)
            .unwrap_or(base)
    };
    format!(
        "{}/{}",
        directory.trim_end_matches('/'),
        url.trim_start_matches('/')
    )
}

pub fn checksum_bytes(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

pub fn normalize_checksum(checksum: &str) -> &str {
    checksum
        .strip_prefix("blake3:")
        .or_else(|| checksum.strip_prefix("BLAKE3:"))
        .unwrap_or(checksum)
}

fn parse_version(version: &str) -> (u64, u64, u64) {
    let mut parts = version
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[cfg(test)]
mod tests {
    use super::{RegistryEntry, RegistryIndex, normalize_checksum, resolve_url};

    fn entry(version: &str) -> RegistryEntry {
        RegistryEntry {
            name: "demo".into(),
            version: version.into(),
            description: String::new(),
            checksum: "blake3:abc".into(),
            url: "demo.coal".into(),
            yanked: false,
        }
    }

    #[test]
    fn selects_the_highest_non_yanked_version() {
        let index = RegistryIndex {
            format: 1,
            packages: vec![entry("0.1.0"), entry("0.3.0"), entry("0.2.0")],
        };
        assert_eq!(index.select("demo", None).unwrap().version, "0.3.0");
        assert_eq!(
            index.select("demo", Some("0.2.0")).unwrap().version,
            "0.2.0"
        );
    }

    #[test]
    fn resolves_relative_package_urls_and_checksum_prefixes() {
        assert_eq!(
            resolve_url("https://example.test/v1/index.json", "pkg.coal"),
            "https://example.test/v1/pkg.coal"
        );
        assert_eq!(normalize_checksum("blake3:abc"), "abc");
    }
}
