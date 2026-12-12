//! Ed25519 signing for release archives and packages.

use std::fs;
use std::path::{Path, PathBuf};

use ring::rand::SystemRandom;
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use serde_json::{Value, json};

pub fn keygen(out: &Path, force: bool) -> Result<(), String> {
    fs::create_dir_all(out).map_err(|error| format!("{}: {error}", out.display()))?;
    let private = out.join("charcoal-signing.key");
    let public = out.join("charcoal-signing.pub");
    if !force && (private.exists() || public.exists()) {
        return Err(format!(
            "{} already exists; pass --force to replace it",
            private.display()
        ));
    }
    let random = SystemRandom::new();
    let document = Ed25519KeyPair::generate_pkcs8(&random)
        .map_err(|_| "cannot generate an Ed25519 key".to_string())?;
    let pair = Ed25519KeyPair::from_pkcs8(document.as_ref())
        .map_err(|_| "cannot parse the generated key".to_string())?;
    fs::write(&private, hex(document.as_ref()))
        .map_err(|error| format!("{}: {error}", private.display()))?;
    fs::write(&public, hex(pair.public_key().as_ref()))
        .map_err(|error| format!("{}: {error}", public.display()))?;
    set_private_permissions(&private)?;
    println!("private key: {}", private.display());
    println!("public key: {}", public.display());
    println!("public key hex: {}", hex(pair.public_key().as_ref()));
    Ok(())
}

pub fn sign(file: &Path, key: &Path, output: Option<&Path>) -> Result<(), String> {
    let bytes = fs::read(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let key_bytes = fs::read(key).map_err(|error| format!("{}: {error}", key.display()))?;
    let key_bytes = hex_decode(String::from_utf8_lossy(&key_bytes).trim())
        .ok_or_else(|| format!("{}: invalid hex private key", key.display()))?;
    let pair = match Ed25519KeyPair::from_pkcs8(&key_bytes) {
        Ok(pair) => pair,
        Err(_) if key_bytes.len() == 32 => Ed25519KeyPair::from_seed_unchecked(&key_bytes)
            .map_err(|_| format!("{}: invalid Ed25519 private key", key.display()))?,
        Err(_) => return Err(format!("{}: invalid Ed25519 private key", key.display())),
    };
    let signature = pair.sign(&bytes);
    let payload = json!({
        "algorithm": "ed25519",
        "public_key": hex(pair.public_key().as_ref()),
        "signature": hex(signature.as_ref()),
        "blake3": blake3::hash(&bytes).to_hex().to_string(),
    });
    let output = output
        .map(Path::to_path_buf)
        .unwrap_or_else(|| signature_path(file));
    fs::write(&output, format!("{payload}\n"))
        .map_err(|error| format!("{}: {error}", output.display()))?;
    println!("signed {} -> {}", file.display(), output.display());
    Ok(())
}

pub fn verify(
    file: &Path,
    signature: Option<&Path>,
    public_key: Option<&Path>,
) -> Result<(), String> {
    let bytes = fs::read(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let signature_path = signature
        .map(Path::to_path_buf)
        .unwrap_or_else(|| signature_path(file));
    let text = fs::read_to_string(&signature_path)
        .map_err(|error| format!("{}: {error}", signature_path.display()))?;
    let payload: Value = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", signature_path.display()))?;
    if payload["algorithm"].as_str() != Some("ed25519") {
        return Err("unsupported signature algorithm".into());
    }
    let embedded = payload["public_key"]
        .as_str()
        .and_then(hex_decode)
        .ok_or_else(|| "signature has no valid public key".to_string())?;
    if let Some(public_key) = public_key {
        let expected = fs::read_to_string(public_key)
            .map_err(|error| format!("{}: {error}", public_key.display()))?;
        let expected = hex_decode(expected.trim())
            .ok_or_else(|| format!("{}: invalid hex public key", public_key.display()))?;
        if expected != embedded {
            return Err("signature public key does not match the trusted key".into());
        }
    }
    let signature = payload["signature"]
        .as_str()
        .and_then(hex_decode)
        .ok_or_else(|| "signature has no valid signature bytes".to_string())?;
    UnparsedPublicKey::new(&ED25519, &embedded)
        .verify(&bytes, &signature)
        .map_err(|_| "Ed25519 signature verification failed".to_string())?;
    let checksum = blake3::hash(&bytes).to_hex().to_string();
    if payload["blake3"].as_str() != Some(checksum.as_str()) {
        return Err("BLAKE3 checksum does not match the file".into());
    }
    println!("verified {} (blake3 {checksum})", file.display());
    Ok(())
}

fn signature_path(file: &Path) -> PathBuf {
    let mut path = file.as_os_str().to_os_string();
    path.push(".sig");
    PathBuf::from(path)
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

#[cfg(unix)]
fn set_private_permissions(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(not(unix))]
fn set_private_permissions(_path: &Path) -> Result<(), String> {
    Ok(())
}
