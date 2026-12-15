use std::path::PathBuf;

use clap::{Parser, Subcommand};
use cortex_cli::build::{BuildFormat, build_file};

#[derive(Parser)]
#[command(name = "cortexc", version, about = "Cortex compiler (legacy alias)")]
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
    cortex_cli::install_broken_pipe_hook();
    std::process::exit(run());
}

fn run() -> i32 {
    match Cli::parse().command {
        Command::Build {
            bytecode: _,
            source,
            output,
        } => build_file(&source, Some(&output), BuildFormat::Exe, true),
    }
}
