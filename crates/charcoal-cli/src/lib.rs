#![forbid(unsafe_code)]

pub mod build;
pub mod bundle;
pub mod diagnostics;
pub mod repl;

use std::fs;
use std::path::{Path, PathBuf};

use charcoal_engine::{LocatedDiagnostic, Project, RunFailureOrProjectError};
use charcoal_pkg::{MANIFEST_FILE, Manifest, find_root};
use charcoal_runtime::{check_source, run_module_capture, run_source_capture};
use charcoal_syntax::Diagnostic;
use clap::{Parser, Subcommand};

use build::{BuildFormat, build_file};

#[derive(Parser)]
#[command(name = "charcoal", version, about = "CharCoal programming language")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run a source file or a compiled .coalc file.
    Run {
        file: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Check a source file without running it.
    Check {
        file: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Build a standalone executable or a .coalc bytecode file.
    Build {
        source: Option<PathBuf>,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long, value_enum, default_value = "exe")]
        emit: BuildFormat,
        #[arg(long, hide = true)]
        bytecode: bool,
    },
    /// Create a new CharCoal project.
    New {
        name: String,
    },
    /// Run every `.coal` file under `tests/`.
    Test {
        path: Option<PathBuf>,
    },
    Repl,
}

pub fn run_cli() -> i32 {
    match Cli::parse().command {
        Command::Run { file, json } => run_file(resolve_source(file), json),
        Command::Check { file, json } => check_file(resolve_source(file), json),
        Command::Build {
            source,
            output,
            emit,
            bytecode,
        } => {
            let source = match resolve_source(source) {
                Ok(source) => source,
                Err(code) => return code,
            };
            let format = if bytecode {
                BuildFormat::Bytecode
            } else {
                emit
            };
            build_file(&source, output.as_deref(), format, false)
        }
        Command::New { name } => new_project(&name),
        Command::Test { path } => run_tests(path),
        Command::Repl => {
            repl::start();
            0
        }
    }
}

fn resolve_source(path: Option<PathBuf>) -> Result<PathBuf, i32> {
    match path {
        Some(path) if path.is_dir() => project_entry(&path),
        Some(path) if path.is_file() => Ok(path),
        Some(path) => {
            eprintln!("charcoal: cannot find {}", path.display());
            Err(1)
        }
        None => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            match find_root(&cwd) {
                Some(root) => project_entry(&root),
                None => {
                    let path = cwd.join("main.coal");
                    if path.is_file() {
                        Ok(path)
                    } else {
                        eprintln!("charcoal: cannot find {}", path.display());
                        Err(1)
                    }
                }
            }
        }
    }
}

fn project_entry(root: &Path) -> Result<PathBuf, i32> {
    if !root.join(MANIFEST_FILE).is_file() {
        let path = root.join("main.coal");
        return if path.is_file() {
            Ok(path)
        } else {
            eprintln!("charcoal: cannot find {}", path.display());
            Err(1)
        };
    }
    let manifest = match Manifest::load(root) {
        Ok(manifest) => manifest,
        Err(error) => {
            eprintln!("charcoal: {error}");
            return Err(1);
        }
    };
    let entry = manifest.entry_path(root);
    if entry.is_file() {
        Ok(entry)
    } else {
        eprintln!("charcoal: entry '{}' not found", entry.display());
        Err(1)
    }
}

fn read_source(path: &Path) -> Result<String, i32> {
    match fs::read_to_string(path) {
        Ok(source) => Ok(source),
        Err(error) => {
            eprintln!("charcoal: {}: {error}", path.display());
            Err(1)
        }
    }
}

fn run_file(path: Result<PathBuf, i32>, json: bool) -> i32 {
    let path = match path {
        Ok(path) => path,
        Err(code) => return code,
    };
    let name = path.display().to_string();
    if path.extension().and_then(|extension| extension.to_str()) == Some("coalc") {
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("charcoal: {}: {error}", path.display());
                return 1;
            }
        };
        let module = match charcoal_bytecode::deserialize(&bytes) {
            Ok(module) => module,
            Err(diagnostics) => return report(&diagnostics, None, &name, json),
        };
        return match run_module_capture(module) {
            Ok(result) => {
                print!("{}", result.output);
                0
            }
            Err(failure) => {
                print!("{}", failure.output);
                report(&failure.diagnostics, None, &name, json)
            }
        };
    }

    let source = match read_source(&path) {
        Ok(source) => source,
        Err(code) => return code,
    };
    if let Ok(project) = Project::open(&path) {
        let label = project.relative(&path).display().to_string();
        return match project.run_source(&source, &label) {
            Ok(result) => {
                print!("{}", result.output);
                0
            }
            Err(RunFailureOrProjectError::Project(error)) => {
                eprintln!("charcoal: {error}");
                1
            }
            Err(RunFailureOrProjectError::Run(failure)) => {
                print!("{}", failure.output);
                report_located(&failure.diagnostics, project.root(), json)
            }
        };
    }
    match run_source_capture(&source, &name) {
        Ok(result) => {
            print!("{}", result.output);
            0
        }
        Err(failure) => {
            print!("{}", failure.output);
            report(&failure.diagnostics, Some(&source), &name, json)
        }
    }
}

fn check_file(path: Result<PathBuf, i32>, json: bool) -> i32 {
    let path = match path {
        Ok(path) => path,
        Err(code) => return code,
    };
    if path.extension().and_then(|extension| extension.to_str()) == Some("coalc") {
        eprintln!("charcoal: check expects a .coal source file");
        return 1;
    }
    let source = match read_source(&path) {
        Ok(source) => source,
        Err(code) => return code,
    };
    let name = path.display().to_string();
    if let Ok(project) = Project::open(&path) {
        let label = project.relative(&path).display().to_string();
        return match project.check_source(&source, &label) {
            Ok(diagnostics) => {
                if diagnostics.is_empty() {
                    0
                } else {
                    report_located(&diagnostics, project.root(), json)
                }
            }
            Err(error) => {
                eprintln!("charcoal: {error}");
                1
            }
        };
    }
    let result = check_source(&source, &name);
    if json {
        match serde_json::to_string(&result.diagnostics) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("charcoal: {error}");
                return 1;
            }
        }
        i32::from(!result.diagnostics.is_empty())
    } else if result.diagnostics.is_empty() {
        0
    } else {
        report(&result.diagnostics, Some(&source), &name, false)
    }
}

fn new_project(name: &str) -> i32 {
    let directory = Path::new(name);
    if directory.exists() {
        eprintln!("charcoal: '{}' already exists", directory.display());
        return 1;
    }
    if let Err(error) = fs::create_dir_all(directory) {
        eprintln!("charcoal: {}: {error}", directory.display());
        return 1;
    }
    let project_name = directory
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(name);
    let manifest = Manifest::new(project_name);
    let manifest_text = match manifest.to_toml() {
        Ok(text) => text,
        Err(error) => {
            eprintln!("charcoal: {error}");
            return 1;
        }
    };
    let manifest_file = directory.join(MANIFEST_FILE);
    if let Err(error) = fs::write(&manifest_file, manifest_text) {
        eprintln!("charcoal: {}: {error}", manifest_file.display());
        return 1;
    }
    let file = directory.join("main.coal");
    let greeting = project_name.replace('"', "\\\"");
    let program = format!("show \"Hello from {greeting}!\"\n");
    if let Err(error) = fs::write(&file, program) {
        eprintln!("charcoal: {}: {error}", file.display());
        return 1;
    }
    eprintln!("Created {}", manifest_file.display());
    eprintln!("Created {}", file.display());
    eprintln!("Next: charcoal run {}", directory.display());
    0
}

fn run_tests(path: Option<PathBuf>) -> i32 {
    let root = match path {
        Some(path) if path.is_dir() => path,
        Some(path) => path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf(),
        None => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            find_root(&cwd).unwrap_or(cwd)
        }
    };
    let tests_dir = root.join("tests");
    if !tests_dir.is_dir() {
        println!("no tests found in {}", tests_dir.display());
        return 0;
    }
    let mut files = Vec::new();
    if let Err(error) = collect_coal_files(&tests_dir, &mut files) {
        eprintln!("charcoal: {}: {error}", tests_dir.display());
        return 1;
    }
    files.sort();
    if files.is_empty() {
        println!("no tests found in {}", tests_dir.display());
        return 0;
    }

    let mut passed = 0;
    let mut failed = 0;
    for file in &files {
        let relative = file.strip_prefix(&root).unwrap_or(file).display();
        let source = match read_source(file) {
            Ok(source) => source,
            Err(_) => {
                println!("test {relative} ... FAILED");
                failed += 1;
                continue;
            }
        };
        let name = file.display().to_string();
        let run = Project::open(file).map(|project| {
            let label = project.relative(file).display().to_string();
            project
                .run_source(&source, &label)
                .map_err(|error| (error, project.root().to_path_buf()))
        });
        match run {
            Ok(Ok(result)) => {
                if !result.output.is_empty() {
                    print!("{}", result.output);
                }
                println!("test {relative} ... ok");
                passed += 1;
            }
            Ok(Err((RunFailureOrProjectError::Run(failure), root))) => {
                print!("{}", failure.output);
                println!("test {relative} ... FAILED");
                diagnostics::print_located(&failure.diagnostics, &root);
                failed += 1;
            }
            Ok(Err((RunFailureOrProjectError::Project(error), _))) => {
                println!("test {relative} ... FAILED");
                eprintln!("charcoal: {error}");
                failed += 1;
            }
            Err(_) => match run_source_capture(&source, &name) {
                Ok(result) => {
                    if !result.output.is_empty() {
                        print!("{}", result.output);
                    }
                    println!("test {relative} ... ok");
                    passed += 1;
                }
                Err(failure) => {
                    print!("{}", failure.output);
                    println!("test {relative} ... FAILED");
                    diagnostics::print(&failure.diagnostics, Some(&source), &name);
                    failed += 1;
                }
            },
        }
    }
    println!("\n{passed} passed; {failed} failed");
    i32::from(failed > 0)
}

fn collect_coal_files(directory: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_coal_files(&path, files)?;
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("coal") {
            files.push(path);
        }
    }
    Ok(())
}

fn report_located(diagnostics: &[LocatedDiagnostic], root: &Path, json: bool) -> i32 {
    if json {
        let plain: Vec<&Diagnostic> = diagnostics
            .iter()
            .map(|diagnostic| &diagnostic.diagnostic)
            .collect();
        match serde_json::to_string(&plain) {
            Ok(text) => println!("{text}"),
            Err(error) => eprintln!("charcoal: {error}"),
        }
    } else {
        diagnostics::print_located(diagnostics, root);
    }
    1
}

fn report(diagnostics: &[Diagnostic], source: Option<&str>, name: &str, json: bool) -> i32 {
    if json {
        match serde_json::to_string(diagnostics) {
            Ok(text) => println!("{text}"),
            Err(error) => eprintln!("charcoal: {error}"),
        }
    } else {
        diagnostics::print(diagnostics, source, name);
    }
    1
}
