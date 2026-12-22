#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};

use cortex_syntax::{SourceId, Stmt, lex, parse};
use serde::{Deserialize, Serialize};

pub mod catalog;
pub mod frameworks;
pub mod manager;
pub mod plugins;
pub mod registry;
pub mod trust;

pub use catalog::{BundledPackage, PackageRecord, catalog, catalog_revision, source};
pub use frameworks::{FrameworkTemplate, framework, frameworks, scaffold};
pub use manager::{
    InstallResult, LOCK_FILE, PackageError, PackageManager, info_catalog, search_catalog,
};
pub use plugins::{PluginTemplate, plugin, plugins};
pub use trust::{TrustStore, TrustStoreError, parse_keys};

pub const MANIFEST_FILE: &str = "cortex.toml";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_entry")]
    pub entry: String,
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
    #[serde(default)]
    pub framework: Option<FrameworkSpec>,
    #[serde(default)]
    pub plugins: Vec<PluginSpec>,
    /// Ed25519 public keys (32-byte hex) trusted for package signatures.
    #[serde(default)]
    pub trusted_keys: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameworkSpec {
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub entry: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSpec {
    pub name: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub hooks: Vec<String>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

impl Manifest {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: default_version(),
            entry: default_entry(),
            dependencies: BTreeMap::new(),
            framework: None,
            plugins: Vec::new(),
            trusted_keys: Vec::new(),
        }
    }

    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let manifest: Self = toml::from_str(text)?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn load(root: &Path) -> Result<Self, ManifestError> {
        let path = root.join(MANIFEST_FILE);
        let text = fs::read_to_string(&path).map_err(|source| ManifestError::Io {
            path: path.clone(),
            source,
        })?;
        let manifest: Self = toml::from_str(&text)?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn save(&self, root: &Path) -> Result<(), ManifestError> {
        let path = root.join(MANIFEST_FILE);
        fs::write(&path, self.to_toml()?).map_err(|source| ManifestError::Io { path, source })?;
        Ok(())
    }

    pub fn entry_path(&self, root: &Path) -> PathBuf {
        root.join(&self.entry)
    }

    pub fn to_toml(&self) -> Result<String, ManifestError> {
        Ok(toml::to_string(self)?)
    }

    pub fn install(&mut self, name: impl Into<String>, version: impl Into<String>) {
        self.dependencies.insert(name.into(), version.into());
    }

    pub fn remove(&mut self, name: &str) -> bool {
        self.dependencies.remove(name).is_some()
    }

    pub fn add_plugin(&mut self, plugin: PluginSpec) {
        if let Some(existing) = self
            .plugins
            .iter_mut()
            .find(|item| item.name == plugin.name)
        {
            *existing = plugin;
        } else {
            self.plugins.push(plugin);
        }
    }

    pub fn remove_plugin(&mut self, name: &str) -> bool {
        let before = self.plugins.len();
        self.plugins.retain(|plugin| plugin.name != name);
        before != self.plugins.len()
    }

    fn validate(&self) -> Result<(), ManifestError> {
        if self.name.trim().is_empty() {
            return Err(ManifestError::Invalid("name cannot be empty".into()));
        }
        if self.entry.trim().is_empty() {
            return Err(ManifestError::Invalid("entry cannot be empty".into()));
        }
        if !is_semver(&self.version) {
            return Err(ManifestError::Invalid(format!(
                "version '{}' must be Semantic Versioning (for example 1.2.3)",
                self.version
            )));
        }
        if let Some(framework) = &self.framework
            && !is_semver(&framework.version)
        {
            return Err(ManifestError::Invalid(format!(
                "framework version '{}' must be Semantic Versioning",
                framework.version
            )));
        }
        for name in self.dependencies.keys() {
            if !safe_name(name) {
                return Err(ManifestError::Invalid(format!(
                    "dependency name '{name}' must contain only letters, digits, '_' or '-'"
                )));
            }
        }
        for key in &self.trusted_keys {
            if !is_public_key_hex(key) {
                return Err(ManifestError::Invalid(format!(
                    "trusted key '{key}' must be 64 hex characters"
                )));
            }
        }
        for plugin in &self.plugins {
            if !safe_name(&plugin.name) {
                return Err(ManifestError::Invalid(format!(
                    "plugin name '{}' must contain only letters, digits, '_' or '-'",
                    plugin.name
                )));
            }
            if let Some(path) = &plugin.path {
                let path = Path::new(path);
                if path.is_absolute()
                    || path.components().any(|component| {
                        matches!(
                            component,
                            Component::ParentDir | Component::RootDir | Component::Prefix(_)
                        )
                    })
                {
                    return Err(ManifestError::Invalid(
                        "plugin path must stay inside the project".into(),
                    ));
                }
            }
        }
        let entry = Path::new(&self.entry);
        if entry.is_absolute()
            || entry.components().any(|component| {
                matches!(
                    component,
                    Component::ParentDir | Component::RootDir | Component::Prefix(_)
                )
            })
        {
            return Err(ManifestError::Invalid(
                "entry must be a relative path inside the project".into(),
            ));
        }
        Ok(())
    }
}

/// Top-level names a package exports (`func` and `class` declarations).
pub fn exports(source: &str) -> std::collections::BTreeSet<String> {
    let lexed = lex(source, 0 as SourceId);
    let parsed = parse(lexed.tokens, 0 as SourceId);
    parsed
        .program
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Stmt::Func { name, .. } | Stmt::Class { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

fn is_public_key_hex(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn find_root(start: &Path) -> Option<PathBuf> {
    let mut current = if start.is_file() {
        match start.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        }
    } else {
        start
    };
    loop {
        if current.join(MANIFEST_FILE).is_file() {
            return Some(current.to_path_buf());
        }
        current = current.parent()?;
    }
}

#[derive(Debug)]
pub enum ManifestError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Parse(toml::de::Error),
    Serialize(toml::ser::Error),
    Invalid(String),
}

impl fmt::Display for ManifestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::Parse(error) => write!(formatter, "invalid {MANIFEST_FILE}: {error}"),
            Self::Serialize(error) => write!(formatter, "cannot write {MANIFEST_FILE}: {error}"),
            Self::Invalid(message) => write!(formatter, "invalid {MANIFEST_FILE}: {message}"),
        }
    }
}

impl std::error::Error for ManifestError {}

impl From<toml::de::Error> for ManifestError {
    fn from(error: toml::de::Error) -> Self {
        Self::Parse(error)
    }
}

impl From<toml::ser::Error> for ManifestError {
    fn from(error: toml::ser::Error) -> Self {
        Self::Serialize(error)
    }
}

pub(crate) fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

/// Accepts SemVer 2.0.0 versions: `MAJOR.MINOR.PATCH`, optional
/// `-prerelease` and optional `+build` metadata.
pub fn is_semver(version: &str) -> bool {
    let (version, build) = match version.split_once('+') {
        Some((version, build)) => (version, Some(build)),
        None => (version, None),
    };
    if let Some(build) = build
        && (build.is_empty()
            || !build.split('.').all(|part| {
                !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            }))
    {
        return false;
    }
    let (core, prerelease) = match version.split_once('-') {
        Some((core, prerelease)) => (core, Some(prerelease)),
        None => (version, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3
        || parts.iter().any(|part| {
            part.is_empty()
                || !part.chars().all(|c| c.is_ascii_digit())
                || (part.len() > 1 && part.starts_with('0'))
        })
    {
        return false;
    }
    if let Some(prerelease) = prerelease {
        if prerelease.is_empty() {
            return false;
        }
        for part in prerelease.split('.') {
            if part.is_empty()
                || !part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                || (part.chars().all(|c| c.is_ascii_digit())
                    && part.len() > 1
                    && part.starts_with('0'))
            {
                return false;
            }
        }
    }
    true
}

fn default_version() -> String {
    "0.1.0".into()
}

fn default_entry() -> String {
    "main.cortex".into()
}

fn default_enabled() -> bool {
    true
}
