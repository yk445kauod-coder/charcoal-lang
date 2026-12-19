use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Manifest, ManifestError, PackageRecord, catalog, registry, source};

pub const LOCK_FILE: &str = "cortex.lock";

pub fn search_catalog(query: &str) -> Vec<PackageRecord> {
    let query = query.to_lowercase();
    catalog()
        .into_iter()
        .filter(|record| {
            record.name.to_lowercase().contains(&query)
                || record.category.to_lowercase().contains(&query)
                || record.description_ar.contains(query.as_str())
                || record.description_en.to_lowercase().contains(&query)
        })
        .collect()
}

pub fn info_catalog(name: &str) -> Option<PackageRecord> {
    catalog().into_iter().find(|record| record.name == name)
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Lockfile {
    #[serde(default)]
    pub packages: BTreeMap<String, LockEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LockEntry {
    pub version: String,
    pub checksum: String,
}

#[derive(Clone, Debug)]
pub struct InstallResult {
    pub name: String,
    pub version: String,
    pub path: PathBuf,
}

pub struct PackageManager {
    root: PathBuf,
    manifest: Manifest,
}

impl PackageManager {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, PackageError> {
        let root = root.into();
        let manifest = Manifest::load(&root)?;
        Ok(Self { root, manifest })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn available(&self) -> Vec<PackageRecord> {
        catalog()
    }

    pub fn installed(&self) -> BTreeMap<String, String> {
        self.manifest.dependencies.clone()
    }

    pub fn search(&self, query: &str) -> Vec<PackageRecord> {
        search_catalog(query)
    }

    pub fn info(&self, name: &str) -> Option<PackageRecord> {
        info_catalog(name)
    }

    pub fn install(&mut self, name: &str) -> Result<InstallResult, PackageError> {
        let record = self
            .info(name)
            .ok_or_else(|| PackageError::NotFound(name.into()))?;
        let text = source(name).ok_or_else(|| PackageError::SourceMissing(name.into()))?;
        let mut prospective = self.manifest.clone();
        prospective.install(record.name, record.version);
        self.validate_dependencies(&prospective.dependencies)?;
        self.validate_namespaces(record.name, text, &prospective.dependencies)?;
        let packages = self.packages_dir()?;
        let path = packages.join(format!("{name}.cortex"));
        self.ensure_target_inside(&path, name)?;
        fs::write(&path, text)?;
        self.manifest = prospective;
        self.manifest.save(&self.root)?;
        self.update_lock()?;
        Ok(InstallResult {
            name: record.name.into(),
            version: record.version.into(),
            path,
        })
    }

    pub fn install_from_registry(
        &mut self,
        name: &str,
        version: Option<&str>,
        registry_url: &str,
    ) -> Result<InstallResult, PackageError> {
        let keys = self.manifest.trusted_keys.clone();
        self.install_from_registry_with_keys(name, version, registry_url, &keys)
    }

    pub fn install_from_registry_with_keys(
        &mut self,
        name: &str,
        version: Option<&str>,
        registry_url: &str,
        keys: &[String],
    ) -> Result<InstallResult, PackageError> {
        let index = registry::fetch_index_verified(registry_url, keys)?;
        let entry = index.select(name, version)?.clone();
        if !crate::safe_name(&entry.name) {
            return Err(PackageError::RegistryInvalid(format!(
                "invalid package name '{}'",
                entry.name
            )));
        }
        let bytes = registry::download(&registry::resolve_url(registry_url, &entry.url))?;
        let actual = registry::checksum_bytes(&bytes);
        let expected = registry::normalize_checksum(&entry.checksum);
        if actual != expected {
            return Err(PackageError::RegistryChecksumMismatch {
                expected: expected.into(),
                actual,
            });
        }
        let signature = if keys.is_empty() {
            None
        } else {
            let signature = entry.signature.as_deref().ok_or_else(|| {
                PackageError::RegistrySignature(format!("package '{}' is not signed", entry.name))
            })?;
            Some(registry::verify_package_signature(&bytes, signature, keys)?)
        };
        let text = String::from_utf8(bytes)
            .map_err(|_| PackageError::RegistryInvalid("package is not UTF-8".into()))?;
        let mut prospective = self.manifest.clone();
        prospective.install(&entry.name, &entry.version);
        self.validate_dependencies_skipping(&prospective.dependencies, Some(&entry.name))?;
        self.validate_namespaces(&entry.name, &text, &prospective.dependencies)?;
        let packages = self.packages_dir()?;
        let path = packages.join(format!("{}.cortex", entry.name));
        self.ensure_target_inside(&path, &entry.name)?;
        fs::write(&path, &text)?;
        if let Some(verified) = signature {
            let mut signature_path = path.as_os_str().to_os_string();
            signature_path.push(".sig");
            fs::write(
                PathBuf::from(signature_path),
                registry::signature_document(&verified, &actual),
            )?;
        }
        self.manifest = prospective;
        self.manifest.save(&self.root)?;
        self.update_lock()?;
        Ok(InstallResult {
            name: entry.name,
            version: entry.version,
            path,
        })
    }

    pub fn remove(&mut self, name: &str) -> Result<bool, PackageError> {
        let mut prospective = self.manifest.clone();
        let removed = prospective.remove(name);
        if removed {
            self.validate_dependencies(&prospective.dependencies)?;
            let path = self.root.join("packages").join(format!("{name}.cortex"));
            self.ensure_target_inside(&path, name)?;
            let signature = self
                .root
                .join("packages")
                .join(format!("{name}.cortex.sig"));
            self.ensure_target_inside(&signature, name)?;
            self.manifest = prospective;
            self.manifest.save(&self.root)?;
            if path.is_file() {
                fs::remove_file(path)?;
            }
            if signature.is_file() {
                fs::remove_file(signature)?;
            }
            self.update_lock()?;
        }
        Ok(removed)
    }

    pub fn lockfile(&self) -> Result<Lockfile, PackageError> {
        let path = self.root.join(LOCK_FILE);
        if !path.is_file() {
            return Ok(Lockfile::default());
        }
        let text = fs::read_to_string(path)?;
        Ok(toml::from_str(&text)?)
    }

    pub fn verify_lock(&self) -> Result<Vec<String>, PackageError> {
        let lockfile = self.lockfile()?;
        for name in self.manifest.dependencies.keys() {
            if !lockfile.packages.contains_key(name) {
                return Err(PackageError::Unlocked(name.clone()));
            }
        }
        for (name, entry) in &lockfile.packages {
            match self.manifest.dependencies.get(name) {
                None => return Err(PackageError::StaleLock(name.clone())),
                Some(version) if version != &entry.version => {
                    return Err(PackageError::VersionMismatch {
                        name: name.clone(),
                        expected: version.clone(),
                        locked: entry.version.clone(),
                    });
                }
                Some(_) => {}
            }
        }
        for (name, version) in &self.manifest.dependencies {
            if let Some(record) = self.info(name)
                && record.version != *version
            {
                return Err(PackageError::VersionUnavailable {
                    name: name.clone(),
                    requested: version.clone(),
                    available: record.version.to_string(),
                });
            }
        }
        let packages = self.root.join("packages");
        let mut verified = Vec::with_capacity(lockfile.packages.len());
        for (name, entry) in &lockfile.packages {
            let path = packages.join(format!("{name}.cortex"));
            self.ensure_target_inside(&path, name)?;
            let text = fs::read_to_string(&path)?;
            let actual = checksum(&text);
            if actual != entry.checksum {
                return Err(PackageError::ChecksumMismatch {
                    name: name.clone(),
                    expected: entry.checksum.clone(),
                    actual,
                });
            }
            verified.push(name.clone());
        }
        Ok(verified)
    }

    fn validate_namespaces(
        &self,
        new_package: &str,
        new_source: &str,
        dependencies: &BTreeMap<String, String>,
    ) -> Result<(), PackageError> {
        let new_exports = crate::exports(new_source);
        for dependency in dependencies.keys() {
            if dependency == new_package {
                continue;
            }
            let Some(text) = self.dependency_source(dependency) else {
                continue;
            };
            for symbol in crate::exports(&text) {
                if new_exports.contains(&symbol) {
                    return Err(PackageError::NamespaceConflict {
                        symbol,
                        package: dependency.clone(),
                        new_package: new_package.into(),
                    });
                }
            }
        }
        Ok(())
    }

    fn validate_dependencies(
        &self,
        dependencies: &BTreeMap<String, String>,
    ) -> Result<(), PackageError> {
        self.validate_dependencies_skipping(dependencies, None)
    }

    fn validate_dependencies_skipping(
        &self,
        dependencies: &BTreeMap<String, String>,
        skip: Option<&str>,
    ) -> Result<(), PackageError> {
        for (name, version) in dependencies {
            if skip == Some(name.as_str()) {
                continue;
            }
            if self.dependency_source(name).is_none() {
                return Err(PackageError::SourceMissing(name.clone()));
            }
            if let Some(record) = self.info(name)
                && record.version != *version
            {
                return Err(PackageError::VersionUnavailable {
                    name: name.clone(),
                    requested: version.clone(),
                    available: record.version.to_string(),
                });
            }
        }
        Ok(())
    }

    pub fn installed_source(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.root.join("packages").join(format!("{name}.cortex"))).ok()
    }

    fn dependency_source(&self, name: &str) -> Option<String> {
        self.installed_source(name)
            .or_else(|| source(name).map(str::to_string))
    }

    fn packages_dir(&self) -> Result<PathBuf, PackageError> {
        let packages = self.root.join("packages");
        fs::create_dir_all(&packages)?;
        if !self.inside_root(&packages) {
            return Err(PackageError::UnsafePath("packages".into()));
        }
        Ok(packages)
    }

    fn ensure_target_inside(&self, path: &Path, name: &str) -> Result<(), PackageError> {
        let candidate = if fs::symlink_metadata(path).is_ok() {
            path
        } else {
            path.parent()
                .ok_or_else(|| PackageError::UnsafePath(name.into()))?
        };
        if !self.inside_root(candidate) {
            return Err(PackageError::UnsafePath(name.into()));
        }
        Ok(())
    }

    fn inside_root(&self, path: &Path) -> bool {
        let Ok(root) = fs::canonicalize(&self.root) else {
            return false;
        };
        let Ok(path) = fs::canonicalize(path) else {
            return false;
        };
        path.starts_with(root)
    }

    pub fn update_lock(&self) -> Result<Lockfile, PackageError> {
        let mut lockfile = Lockfile::default();
        let mut resolved = Vec::with_capacity(self.manifest.dependencies.len());
        for (name, version) in &self.manifest.dependencies {
            let text = self
                .dependency_source(name)
                .ok_or_else(|| PackageError::SourceMissing(name.clone()))?;
            self.validate_namespaces(name, &text, &self.manifest.dependencies)?;
            if let Some(record) = self.info(name)
                && record.version != *version
            {
                return Err(PackageError::VersionUnavailable {
                    name: name.clone(),
                    requested: version.clone(),
                    available: record.version.to_string(),
                });
            }
            resolved.push((name, version, text));
        }
        let packages = self.packages_dir()?;
        for (name, version, text) in resolved {
            let path = packages.join(format!("{name}.cortex"));
            self.ensure_target_inside(&path, name)?;
            if !path.is_file() {
                fs::write(&path, &text)?;
            }
            lockfile.packages.insert(
                name.clone(),
                LockEntry {
                    version: version.clone(),
                    checksum: checksum(&text),
                },
            );
        }
        fs::write(self.root.join(LOCK_FILE), toml::to_string(&lockfile)?)?;
        Ok(lockfile)
    }
}

pub fn checksum(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

#[derive(Debug)]
pub enum PackageError {
    Manifest(ManifestError),
    Io(std::io::Error),
    TomlSerialize(toml::ser::Error),
    TomlParse(toml::de::Error),
    NotFound(String),
    SourceMissing(String),
    FrameworkMissing(String),
    PluginMissing(String),
    Unlocked(String),
    StaleLock(String),
    VersionMismatch {
        name: String,
        expected: String,
        locked: String,
    },
    ChecksumMismatch {
        name: String,
        expected: String,
        actual: String,
    },
    VersionUnavailable {
        name: String,
        requested: String,
        available: String,
    },
    NamespaceConflict {
        symbol: String,
        package: String,
        new_package: String,
    },
    UnsafePath(String),
    RegistryFormat(u32),
    RegistryPackageNotFound(String),
    RegistryVersionNotFound {
        name: String,
        version: String,
    },
    RegistryInvalid(String),
    RegistrySignature(String),
    RegistryChecksumMismatch {
        expected: String,
        actual: String,
    },
}

impl fmt::Display for PackageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Manifest(error) => write!(formatter, "{error}"),
            Self::Io(error) => write!(formatter, "{error}"),
            Self::TomlSerialize(error) => write!(formatter, "{error}"),
            Self::TomlParse(error) => write!(formatter, "{error}"),
            Self::NotFound(name) => write!(formatter, "package '{name}' is not in the catalog"),
            Self::SourceMissing(name) => {
                write!(formatter, "package '{name}' has no bundled source")
            }
            Self::FrameworkMissing(name) => {
                write!(formatter, "framework '{name}' is not available")
            }
            Self::PluginMissing(name) => write!(formatter, "plugin '{name}' is not available"),
            Self::Unlocked(name) => {
                write!(
                    formatter,
                    "dependency '{name}' has no lockfile entry; run 'cortex pkg update'"
                )
            }
            Self::StaleLock(name) => {
                write!(
                    formatter,
                    "lockfile entry '{name}' is not a dependency; run 'cortex pkg update'"
                )
            }
            Self::VersionMismatch {
                name,
                expected,
                locked,
            } => write!(
                formatter,
                "lockfile version mismatch for '{name}': manifest has {expected}, lock has {locked}; run 'cortex pkg update'"
            ),
            Self::ChecksumMismatch {
                name,
                expected,
                actual,
            } => write!(
                formatter,
                "checksum mismatch for '{name}': expected {expected}, found {actual}"
            ),
            Self::VersionUnavailable {
                name,
                requested,
                available,
            } => write!(
                formatter,
                "package '{name}' version {requested} is not available; catalog has {available}"
            ),
            Self::NamespaceConflict {
                symbol,
                package,
                new_package,
            } => write!(
                formatter,
                "'{symbol}' is exported by both '{package}' and '{new_package}'"
            ),
            Self::UnsafePath(name) => {
                write!(formatter, "package path for '{name}' escapes the project")
            }
            Self::RegistryFormat(format) => {
                write!(formatter, "unsupported registry index format {format}")
            }
            Self::RegistryPackageNotFound(name) => {
                write!(formatter, "package '{name}' is not in the registry")
            }
            Self::RegistryVersionNotFound { name, version } => {
                write!(
                    formatter,
                    "package '{name}' version {version} is not in the registry"
                )
            }
            Self::RegistryInvalid(message) => write!(formatter, "registry: {message}"),
            Self::RegistrySignature(message) => {
                write!(formatter, "registry signature: {message}")
            }
            Self::RegistryChecksumMismatch { expected, actual } => write!(
                formatter,
                "registry checksum mismatch: expected {expected}, found {actual}"
            ),
        }
    }
}

impl std::error::Error for PackageError {}

impl From<ManifestError> for PackageError {
    fn from(error: ManifestError) -> Self {
        Self::Manifest(error)
    }
}

impl From<std::io::Error> for PackageError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<toml::ser::Error> for PackageError {
    fn from(error: toml::ser::Error) -> Self {
        Self::TomlSerialize(error)
    }
}

impl From<toml::de::Error> for PackageError {
    fn from(error: toml::de::Error) -> Self {
        Self::TomlParse(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namespace_conflicts_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let mut manifest = Manifest::new("demo");
        manifest.install("text_basic", "0.1.0");
        manifest.save(dir.path()).unwrap();
        let manager = PackageManager::open(dir.path()).unwrap();
        let conflict = "func text_basic_upper s {\n  return s\n}\n";
        let error = manager
            .validate_namespaces("other", conflict, &manager.manifest.dependencies)
            .unwrap_err();
        assert!(matches!(error, PackageError::NamespaceConflict { .. }));
    }

    #[test]
    fn signed_registry_install_verifies_and_records_signatures() {
        use ring::rand::SystemRandom;
        use ring::signature::{Ed25519KeyPair, KeyPair};

        let dir = tempfile::tempdir().unwrap();
        let registry_dir = dir.path().join("registry");
        let project = dir.path().join("project");
        fs::create_dir_all(&registry_dir).unwrap();
        fs::create_dir_all(&project).unwrap();

        let random = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&random).unwrap();
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let public = hex_bytes(pair.public_key().as_ref());

        let package = "func demo {\n  return 1\n}\n";
        fs::write(registry_dir.join("demo.cortex"), package).unwrap();
        let checksum = registry::checksum_bytes(package.as_bytes());
        let package_signature = hex_bytes(pair.sign(package.as_bytes()).as_ref());
        let index = serde_json::json!({
            "format": 1,
            "packages": [{
                "name": "demo",
                "version": "0.1.0",
                "description": "",
                "checksum": checksum,
                "url": "demo.cortex",
                "yanked": false,
                "signature": package_signature,
            }]
        })
        .to_string();
        fs::write(registry_dir.join("index.json"), &index).unwrap();
        let index_signature = hex_bytes(pair.sign(index.as_bytes()).as_ref());
        let signature_document = serde_json::json!({
            "algorithm": "ed25519",
            "public_key": public,
            "signature": index_signature,
            "blake3": registry::checksum_bytes(index.as_bytes()),
        })
        .to_string();
        fs::write(registry_dir.join("index.json.sig"), signature_document).unwrap();

        let manifest = Manifest::new("app");
        manifest.save(&project).unwrap();

        let url = format!("file://{}", registry_dir.join("index.json").display());
        let mut manager = PackageManager::open(&project).unwrap();
        let result = manager
            .install_from_registry_with_keys("demo", None, &url, std::slice::from_ref(&public))
            .unwrap();
        assert_eq!(result.version, "0.1.0");
        assert!(result.path.is_file());
        let mut signature_path = result.path.as_os_str().to_os_string();
        signature_path.push(".sig");
        assert!(PathBuf::from(signature_path).is_file());
        assert_eq!(manager.verify_lock().unwrap(), vec!["demo".to_string()]);

        fs::write(
            registry_dir.join("index.json"),
            "{\"format\":1,\"packages\":[]}",
        )
        .unwrap();
        let mut manager = PackageManager::open(&project).unwrap();
        let error = manager
            .install_from_registry_with_keys("demo", None, &url, std::slice::from_ref(&public))
            .unwrap_err();
        assert!(matches!(error, PackageError::RegistrySignature(_)));
    }

    fn hex_bytes(bytes: &[u8]) -> String {
        let mut output = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            output.push_str(&format!("{byte:02x}"));
        }
        output
    }
}
