use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Manifest, ManifestError, PackageRecord, catalog, source};

pub const LOCK_FILE: &str = "charcoal.lock";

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

    pub fn info(&self, name: &str) -> Option<PackageRecord> {
        catalog().into_iter().find(|record| record.name == name)
    }

    pub fn install(&mut self, name: &str) -> Result<InstallResult, PackageError> {
        let record = self
            .info(name)
            .ok_or_else(|| PackageError::NotFound(name.into()))?;
        let text = source(name).ok_or_else(|| PackageError::SourceMissing(name.into()))?;
        let packages = self.root.join("packages");
        fs::create_dir_all(&packages)?;
        let path = packages.join(format!("{name}.coal"));
        fs::write(&path, text)?;
        self.manifest.install(record.name, record.version);
        self.manifest.save(&self.root)?;
        self.update_lock()?;
        Ok(InstallResult {
            name: record.name.into(),
            version: record.version.into(),
            path,
        })
    }

    pub fn remove(&mut self, name: &str) -> Result<bool, PackageError> {
        let removed = self.manifest.remove(name);
        if removed {
            self.manifest.save(&self.root)?;
            let path = self.root.join("packages").join(format!("{name}.coal"));
            if path.is_file() {
                fs::remove_file(path)?;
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

    pub fn update_lock(&self) -> Result<Lockfile, PackageError> {
        let mut lockfile = Lockfile::default();
        let packages = self.root.join("packages");
        fs::create_dir_all(&packages)?;
        for (name, version) in &self.manifest.dependencies {
            if let Some(text) = source(name) {
                fs::write(packages.join(format!("{name}.coal")), text)?;
                lockfile.packages.insert(
                    name.clone(),
                    LockEntry {
                        version: version.clone(),
                        checksum: checksum(text),
                    },
                );
            }
        }
        fs::write(self.root.join(LOCK_FILE), toml::to_string(&lockfile)?)?;
        Ok(lockfile)
    }
}

pub fn checksum(text: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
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
