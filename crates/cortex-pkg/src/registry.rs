//! Remote package registry index and download client.

use std::io::Read;
use std::time::Duration;

use ring::signature::{ED25519, UnparsedPublicKey};
use serde::Deserialize;
use serde_json::Value;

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
    /// Ed25519 signature over the package bytes (hex or a signature document).
    #[serde(default)]
    pub signature: Option<String>,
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
    fetch_index_verified(base, &[])
}

pub fn fetch_index_verified(
    base: &str,
    trusted_keys: &[String],
) -> Result<RegistryIndex, PackageError> {
    let bytes = download(base)?;
    if !trusted_keys.is_empty() {
        let signature = download(&format!("{base}.sig"))?;
        verify_signature_document(&bytes, &signature, trusted_keys)?;
    }
    serde_json::from_slice(&bytes).map_err(|error| PackageError::RegistryInvalid(error.to_string()))
}

pub fn download(url: &str) -> Result<Vec<u8>, PackageError> {
    if let Some(path) = url.strip_prefix("file://") {
        let bytes = std::fs::read(path).map_err(PackageError::Io)?;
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
        return Ok(bytes);
    }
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

#[derive(Clone, Debug)]
pub struct VerifiedSignature {
    pub public_key: Vec<u8>,
    pub signature: Vec<u8>,
}

pub fn verify_package_signature(
    bytes: &[u8],
    signature: &str,
    trusted_keys: &[String],
) -> Result<VerifiedSignature, PackageError> {
    verify_signature_document(bytes, signature.as_bytes(), trusted_keys)
}

pub fn verify_signature_document(
    bytes: &[u8],
    document: &[u8],
    trusted_keys: &[String],
) -> Result<VerifiedSignature, PackageError> {
    let text = std::str::from_utf8(document)
        .map_err(|_| PackageError::RegistrySignature("signature is not UTF-8".into()))?;
    let text = text.trim();
    let (signature_text, embedded_key) = match serde_json::from_str::<Value>(text) {
        Ok(payload) => {
            let signature = payload["signature"].as_str().ok_or_else(|| {
                PackageError::RegistrySignature("signature document has no signature".into())
            })?;
            let key = payload["public_key"].as_str().and_then(hex_decode);
            (signature.to_string(), key)
        }
        Err(_) => (text.to_string(), None),
    };
    let signature_bytes = hex_decode(&signature_text)
        .ok_or_else(|| PackageError::RegistrySignature("signature is not hex".into()))?;
    let keys: Vec<Vec<u8>> = trusted_keys
        .iter()
        .filter_map(|key| hex_decode(key))
        .collect();
    if keys.is_empty() {
        return Err(PackageError::RegistrySignature(
            "no trusted keys are configured".into(),
        ));
    }
    for key in keys {
        if let Some(embedded) = &embedded_key {
            if embedded != &key {
                continue;
            }
        }
        if UnparsedPublicKey::new(&ED25519, &key)
            .verify(bytes, &signature_bytes)
            .is_ok()
        {
            return Ok(VerifiedSignature {
                public_key: key,
                signature: signature_bytes,
            });
        }
    }
    Err(PackageError::RegistrySignature(
        "signature does not match any trusted key".into(),
    ))
}

pub fn signature_document(verified: &VerifiedSignature, checksum: &str) -> String {
    let mut document = serde_json::json!({
        "algorithm": "ed25519",
        "public_key": hex(&verified.public_key),
        "signature": hex(&verified.signature),
        "blake3": checksum,
    })
    .to_string();
    document.push('\n');
    document
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push_str(&format!("{byte:02x}"));
    }
    output
}

fn hex_decode(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    let mut bytes = Vec::with_capacity(text.len() / 2);
    for index in (0..text.len()).step_by(2) {
        bytes.push(u8::from_str_radix(text.get(index..index + 2)?, 16).ok()?);
    }
    Some(bytes)
}

pub fn resolve_url(base: &str, url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file://") {
        return url.to_string();
    }
    if let Some(path) = base.strip_prefix("file://") {
        let path = std::path::Path::new(path);
        let parent = path.parent().unwrap_or(path);
        return format!("file://{}", parent.join(url).display());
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
    use super::{
        RegistryEntry, RegistryIndex, hex, normalize_checksum, resolve_url,
        verify_signature_document,
    };
    use crate::PackageError;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    fn entry(version: &str) -> RegistryEntry {
        RegistryEntry {
            name: "demo".into(),
            version: version.into(),
            description: String::new(),
            checksum: "blake3:abc".into(),
            url: "demo.cortex".into(),
            yanked: false,
            signature: None,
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
            resolve_url("https://example.test/v1/index.json", "pkg.cortex"),
            "https://example.test/v1/pkg.cortex"
        );
        assert_eq!(normalize_checksum("blake3:abc"), "abc");
        let expected = format!(
            "file://{}",
            std::path::Path::new("/tmp/reg")
                .join("pkg.cortex")
                .display()
        );
        assert_eq!(
            resolve_url("file:///tmp/reg/index.json", "pkg.cortex"),
            expected
        );
    }

    #[test]
    fn verifies_ed25519_documents_and_raw_signatures() {
        let random = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&random).unwrap();
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let public = hex(pair.public_key().as_ref());
        let payload = b"signed payload";
        let signature = hex(pair.sign(payload).as_ref());
        let document = format!(
            "{{\"algorithm\":\"ed25519\",\"public_key\":\"{public}\",\"signature\":\"{signature}\",\"blake3\":\"x\"}}"
        );
        let verified =
            verify_signature_document(payload, document.as_bytes(), std::slice::from_ref(&public))
                .unwrap();
        assert_eq!(verified.public_key.as_slice(), pair.public_key().as_ref());
        assert_eq!(verified.signature.as_slice(), pair.sign(payload).as_ref());
        let verified = verify_signature_document(payload, signature.as_bytes(), &[public]).unwrap();
        assert_eq!(verified.signature.as_slice(), pair.sign(payload).as_ref());
    }

    #[test]
    fn rejects_signatures_from_untrusted_keys() {
        let random = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&random).unwrap();
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let payload = b"signed payload";
        let signature = hex(pair.sign(payload).as_ref());
        let other_pkcs8 = Ed25519KeyPair::generate_pkcs8(&random).unwrap();
        let other = Ed25519KeyPair::from_pkcs8(other_pkcs8.as_ref()).unwrap();
        let other_public = hex(other.public_key().as_ref());
        let error =
            verify_signature_document(payload, signature.as_bytes(), &[other_public]).unwrap_err();
        assert!(matches!(error, PackageError::RegistrySignature(_)));
    }
}
