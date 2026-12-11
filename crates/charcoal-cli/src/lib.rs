#![forbid(unsafe_code)]

pub mod bundle;
pub mod repl;

use std::path::{Path, PathBuf};

use charcoal_runtime::{check_source, run_source};
use charcoal_syntax::{Diagnostic, SourceMap};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "charcoal", version, about = "CharCoal programming language")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Run {
        file: PathBuf,
    },
    Check {
        file: PathBuf,
        #[arg(long)]
        json: bool,
    },
    Repl,
}

pub fn run_cli() -> i32 {
    match Cli::parse().command {
        Command::Run { file } => run_file(&file),
        Command::Check { file, json } => check_file(&file, json),
        Command::Repl => {
            repl::start();
            0
        }
    }
}

fn read_source(path: &Path) -> Result<String, i32> {
    match std::fs::read_to_string(path) {
        Ok(source) => Ok(source),
        Err(error) => {
            eprintln!("{}: {error}", path.display());
            Err(1)
        }
    }
}

fn run_file(path: &Path) -> i32 {
    let source = match read_source(path) {
        Ok(source) => source,
        Err(code) => return code,
    };
    let name = path.display().to_string();
    match run_source(&source, &name) {
        Ok(result) => {
            print!("{}", result.output);
            0
        }
        Err(diagnostics) => {
            print_diagnostics(&diagnostics, &source, &name);
            1
        }
    }
}

fn check_file(path: &Path, json: bool) -> i32 {
    let source = match read_source(path) {
        Ok(source) => source,
        Err(code) => return code,
    };
    let name = path.display().to_string();
    let result = check_source(&source, &name);
    if json {
        match serde_json::to_string(&result.diagnostics) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("{error}");
                return 1;
            }
        }
    } else {
        print_diagnostics(&result.diagnostics, &source, &name);
    }
    i32::from(!result.diagnostics.is_empty())
}

fn print_diagnostics(diagnostics: &[Diagnostic], source: &str, name: &str) {
    let mut map = SourceMap::new();
    map.add(name, source);
    for diagnostic in diagnostics {
        let (line, column) = map.line_col(diagnostic.span);
        eprintln!(
            "{name}:{line}:{column}: {}: {} / {}",
            diagnostic.code, diagnostic.message_en, diagnostic.message_ar
        );
        if let Some(hint) = &diagnostic.hint {
            eprintln!("  hint: {hint}");
        }
    }
}
