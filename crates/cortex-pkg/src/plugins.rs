use std::fs;
use std::path::Path;

use crate::manager::PackageError;
use crate::{Manifest, PluginSpec};

pub struct PluginTemplate {
    pub name: &'static str,
    pub version: &'static str,
    pub description_ar: &'static str,
    pub description_en: &'static str,
    pub hooks: &'static [&'static str],
    pub source: &'static str,
}

pub fn plugins() -> &'static [PluginTemplate] {
    &[
        PluginTemplate {
            name: "format",
            version: "0.1.0",
            description_ar: "تنسيق الكود عند البناء والتشغيل",
            description_en: "Format source on build and run",
            hooks: &["on_start", "on_run", "on_build"],
            source: include_str!("../../../plugins/format.cortex"),
        },
        PluginTemplate {
            name: "lint",
            version: "0.1.0",
            description_ar: "فحص أسلوب الكود",
            description_en: "Check source style",
            hooks: &["on_start", "on_run", "on_build"],
            source: include_str!("../../../plugins/lint.cortex"),
        },
        PluginTemplate {
            name: "trace",
            version: "0.1.0",
            description_ar: "تتبع خطوات التشغيل",
            description_en: "Trace runtime hooks",
            hooks: &["on_start", "on_run"],
            source: include_str!("../../../plugins/trace.cortex"),
        },
    ]
}

pub fn plugin(name: &str) -> Option<&'static PluginTemplate> {
    plugins().iter().find(|plugin| plugin.name == name)
}

pub fn add_to_project(root: &Path, name: &str) -> Result<PluginSpec, PackageError> {
    let template = plugin(name).ok_or_else(|| PackageError::PluginMissing(name.into()))?;
    let directory = root.join("plugins");
    fs::create_dir_all(&directory)?;
    fs::write(directory.join(format!("{name}.cortex")), template.source)?;
    let mut manifest = Manifest::load(root)?;
    let spec = PluginSpec {
        name: template.name.into(),
        path: Some(format!("plugins/{name}.cortex")),
        hooks: template
            .hooks
            .iter()
            .map(|hook| (*hook).to_string())
            .collect(),
        enabled: true,
    };
    manifest.add_plugin(spec.clone());
    manifest.save(root)?;
    Ok(spec)
}

pub fn remove_from_project(root: &Path, name: &str) -> Result<bool, PackageError> {
    let mut manifest = Manifest::load(root)?;
    let removed = manifest.remove_plugin(name);
    if removed {
        manifest.save(root)?;
        let path = root.join("plugins").join(format!("{name}.cortex"));
        if path.is_file() {
            fs::remove_file(path)?;
        }
    }
    Ok(removed)
}
