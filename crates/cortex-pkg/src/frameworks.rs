use std::fs;
use std::path::Path;

use crate::manager::PackageError;
use crate::plugins::plugin;
use crate::{FrameworkSpec, Manifest, PluginSpec, catalog};

pub struct FrameworkTemplate {
    pub name: &'static str,
    pub version: &'static str,
    pub description_ar: &'static str,
    pub description_en: &'static str,
    pub dependencies: &'static [&'static str],
    pub files: &'static [(&'static str, &'static str)],
}

pub fn frameworks() -> &'static [FrameworkTemplate] {
    &[
        FrameworkTemplate {
            name: "blank",
            version: "0.1.0",
            description_ar: "تطبيق Cortex فارغ",
            description_en: "Minimal Cortex application",
            dependencies: &[],
            files: &[
                (
                    "framework.toml",
                    include_str!("../../../frameworks/blank/framework.toml"),
                ),
                (
                    "main.cortex",
                    include_str!("../../../frameworks/blank/main.cortex"),
                ),
            ],
        },
        FrameworkTemplate {
            name: "cli",
            version: "0.1.0",
            description_ar: "تطبيق سطر أوامر",
            description_en: "Command-line application",
            dependencies: &[],
            files: &[
                (
                    "framework.toml",
                    include_str!("../../../frameworks/cli/framework.toml"),
                ),
                (
                    "main.cortex",
                    include_str!("../../../frameworks/cli/main.cortex"),
                ),
            ],
        },
        FrameworkTemplate {
            name: "web",
            version: "0.1.0",
            description_ar: "قالب لصفحات الويب (HTML/CSS)",
            description_en: "Web pages (HTML/CSS/DOM)",
            dependencies: &["web_url"],
            files: &[
                (
                    "framework.toml",
                    include_str!("../../../frameworks/web/framework.toml"),
                ),
                ("web.toml", include_str!("../../../frameworks/web/web.toml")),
                (
                    "main.cortex",
                    include_str!("../../../frameworks/web/main.cortex"),
                ),
            ],
        },
        FrameworkTemplate {
            name: "ai",
            version: "0.1.0",
            description_ar: "قالب للذكاء الاصطناعي والمتجهات",
            description_en: "AI and machine-learning helpers",
            dependencies: &["ai_vector", "ai_linear", "ai_knn", "ai_metrics"],
            files: &[
                (
                    "framework.toml",
                    include_str!("../../../frameworks/ai/framework.toml"),
                ),
                (
                    "main.cortex",
                    include_str!("../../../frameworks/ai/main.cortex"),
                ),
            ],
        },
        FrameworkTemplate {
            name: "robotics",
            version: "0.1.0",
            description_ar: "قالب للروبوتات والتحكم",
            description_en: "Robotics and control helpers",
            dependencies: &["robot_kinematics"],
            files: &[
                (
                    "framework.toml",
                    include_str!("../../../frameworks/robotics/framework.toml"),
                ),
                (
                    "main.cortex",
                    include_str!("../../../frameworks/robotics/main.cortex"),
                ),
            ],
        },
        FrameworkTemplate {
            name: "game",
            version: "0.1.0",
            description_ar: "قالب للألعاب والشبكات",
            description_en: "Game grids and scoring",
            dependencies: &["game_grid"],
            files: &[
                (
                    "framework.toml",
                    include_str!("../../../frameworks/game/framework.toml"),
                ),
                (
                    "main.cortex",
                    include_str!("../../../frameworks/game/main.cortex"),
                ),
            ],
        },
    ]
}

pub fn framework(name: &str) -> Option<&'static FrameworkTemplate> {
    frameworks().iter().find(|framework| framework.name == name)
}

fn escape_coal_string(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            other => escaped.push(other),
        }
    }
    escaped
}

pub fn scaffold(root: &Path, project_name: &str, framework_name: &str) -> Result<(), PackageError> {
    let template = framework(framework_name)
        .ok_or_else(|| PackageError::FrameworkMissing(framework_name.into()))?;
    fs::create_dir_all(root)?;
    for (relative, text) in template.files {
        let path = root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, text)?;
    }

    if template.name == "blank" {
        let greeting = escape_coal_string(project_name);
        fs::write(
            root.join("main.cortex"),
            format!("show \"Hello from {greeting}!\"\n"),
        )?;
    }

    let mut manifest = Manifest::new(project_name);
    manifest.framework = Some(FrameworkSpec {
        name: template.name.into(),
        version: template.version.into(),
        entry: Some(manifest.entry.clone()),
    });
    let catalog = catalog();
    for dependency in template.dependencies {
        let version = catalog
            .iter()
            .find(|record| record.name == *dependency)
            .map(|record| record.version)
            .unwrap_or("0.1.0");
        manifest.install(*dependency, version);
        if let Some(text) = crate::source(dependency) {
            let directory = root.join("packages");
            fs::create_dir_all(&directory)?;
            fs::write(directory.join(format!("{dependency}.cortex")), text)?;
        }
    }
    for plugin_name in ["format", "lint"] {
        if let Some(plugin) = plugin(plugin_name) {
            let plugin_path = root.join("plugins").join(format!("{plugin_name}.cortex"));
            if let Some(parent) = plugin_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(plugin_path, plugin.source)?;
            manifest.add_plugin(PluginSpec {
                name: plugin.name.into(),
                path: Some(format!("plugins/{plugin_name}.cortex")),
                hooks: plugin
                    .hooks
                    .iter()
                    .map(|hook| (*hook).to_string())
                    .collect(),
                enabled: true,
            });
        }
    }
    manifest.save(root)?;
    let readme = format!(
        "# {project_name}\n\nCreated with the Cortex `{}` framework.\n\nRun with:\n\n```sh\ncortex run\n```\n",
        template.name
    );
    fs::write(root.join("README.md"), readme)?;
    Ok(())
}
