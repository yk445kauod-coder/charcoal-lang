use std::fs;
use std::path::{Path, PathBuf};

use clap::ValueEnum;

use crate::bundle;
use charcoal_engine::Project;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum BuildFormat {
    Exe,
    Bytecode,
    Web,
}

pub fn build_file(source: &Path, output: Option<&Path>, format: BuildFormat, quiet: bool) -> i32 {
    let text = match fs::read_to_string(source) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("charcoal: {}: {error}", source.display());
            return 1;
        }
    };
    let name = source.display().to_string();
    let text = if let Ok(project) = Project::open(source) {
        let label = project.relative(source).display().to_string();
        match project.expand_source(&text, &label) {
            Ok(expanded) => expanded.source,
            Err(error) => {
                eprintln!("charcoal: {error}");
                return 1;
            }
        }
    } else {
        text
    };
    let module = match charcoal_runtime::compile_source(&text, &name) {
        Ok(module) => module,
        Err(diagnostics) => {
            crate::diagnostics::print(&diagnostics, Some(&text), &name);
            return 1;
        }
    };

    let output = output
        .map(Path::to_path_buf)
        .unwrap_or_else(|| default_output(source, format));
    if output == source {
        eprintln!(
            "charcoal: refusing to overwrite source file {}",
            source.display()
        );
        return 1;
    }
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(error) = fs::create_dir_all(parent) {
                eprintln!("charcoal: {}: {error}", parent.display());
                return 1;
            }
        }
    }

    let result = match format {
        BuildFormat::Bytecode => {
            let bytes = charcoal_bytecode::serialize(&module);
            fs::write(&output, bytes)
        }
        BuildFormat::Exe => {
            let Some(launcher) = launcher_path() else {
                eprintln!("charcoal: cannot find the charcoal launcher next to this executable");
                return 2;
            };
            let bytes = charcoal_bytecode::serialize(&module);
            bundle::append_bundle(&launcher, &bytes, &output)
        }
        BuildFormat::Web => {
            let meta = match Project::open(source) {
                Ok(project) => {
                    charcoal_web::WebMeta::from_project(project.root(), &project.manifest().name)
                }
                Err(_) => charcoal_web::WebMeta::from_title(
                    source
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or("CharCoal"),
                ),
            };
            let bytes = charcoal_bytecode::serialize(&module);
            charcoal_web::write_web(&output, &meta, &bytes).map(|_| ())
        }
    };

    match result {
        Ok(()) => {
            if !quiet {
                eprintln!("Built {}", output.display());
            }
            0
        }
        Err(error) => {
            eprintln!("charcoal: {}: {error}", output.display());
            1
        }
    }
}

fn default_output(source: &Path, format: BuildFormat) -> PathBuf {
    match format {
        BuildFormat::Exe => output_path(&source.with_extension("")),
        BuildFormat::Bytecode => source.with_extension("coalc"),
        BuildFormat::Web => source
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("dist")
            .join("web"),
    }
}

fn launcher_path() -> Option<PathBuf> {
    let current = std::env::current_exe().ok()?;
    let directory = current.parent()?;
    let name = if cfg!(windows) {
        "charcoal.exe"
    } else {
        "charcoal"
    };
    let candidate = directory.join(name);
    candidate.is_file().then_some(candidate)
}

fn output_path(output: &Path) -> PathBuf {
    if cfg!(windows) && output.extension().is_none() {
        output.with_extension("exe")
    } else {
        output.to_path_buf()
    }
}
