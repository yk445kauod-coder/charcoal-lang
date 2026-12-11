use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "charcoalc", version, about = "CharCoal compiler")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Build {
        #[arg(long)]
        bytecode: bool,
        source: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },
}

fn main() {
    std::process::exit(run());
}

fn run() -> i32 {
    match Cli::parse().command {
        Command::Build {
            bytecode,
            source,
            output,
        } => build(bytecode, &source, &output),
    }
}

fn build(bytecode: bool, source: &Path, output: &Path) -> i32 {
    if !bytecode {
        eprintln!("charcoalc: only --bytecode is supported in M1a");
        return 2;
    }
    let text = match std::fs::read_to_string(source) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("{}: {error}", source.display());
            return 1;
        }
    };
    let name = source.display().to_string();
    let module = match charcoal_runtime::compile_source(&text, &name) {
        Ok(module) => module,
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                eprintln!(
                    "{}: {} / {}",
                    diagnostic.code, diagnostic.message_en, diagnostic.message_ar
                );
            }
            return 1;
        }
    };
    let launcher = match launcher_path() {
        Some(path) => path,
        None => {
            eprintln!("charcoalc: cannot find the charcoal launcher next to this executable");
            return 2;
        }
    };
    let bytes = charcoal_bytecode::serialize(&module);
    let output = output_path(output);
    match charcoal_cli::bundle::append_bundle(&launcher, &bytes, &output) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{}: {error}", output.display());
            1
        }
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
