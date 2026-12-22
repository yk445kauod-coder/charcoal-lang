#![forbid(unsafe_code)]

pub mod build;
pub mod bundle;
pub mod dap;
mod debug;
pub mod diagnostics;
mod eval;
pub mod format;
pub mod migrate;
pub mod repl;
pub mod sign;
pub mod tui;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};
use cortex_engine::{
    LocatedDiagnostic, Project, RunFailureOrProjectError, expand_standalone_source,
    locate_diagnostics,
};
use cortex_pkg::{
    LOCK_FILE, MANIFEST_FILE, Manifest, PackageManager, TrustStore, find_root, framework,
    frameworks, parse_keys, plugins, scaffold,
};
use cortex_runtime::{
    RunOptions, check_source, parse_byte_count, run_module_stdin_with, run_module_with_host,
    run_source_stdin_with, run_source_with_host,
};
use cortex_syntax::Diagnostic;
use cortex_vm::Host;

use build::{BuildFormat, build_file};

#[derive(Parser)]
#[command(name = "cortex", version, about = "Cortex programming language")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run a source file or a compiled .cortexc file.
    Run {
        file: Option<PathBuf>,
        #[arg(long)]
        json: bool,
        /// Heap limit in bytes or with a k/m/g suffix (default 67108864).
        #[arg(long = "heap", value_name = "BYTES", value_parser = parse_byte_count)]
        heap: Option<usize>,
        /// Wall-clock limit in seconds (default: 30, 0 disables).
        #[arg(long, value_name = "SECS", conflicts_with = "no_timeout")]
        timeout: Option<u64>,
        /// Disable the default wall-clock limit.
        #[arg(long)]
        no_timeout: bool,
        /// Maximum call depth before CTX312 (default 1000).
        #[arg(long, value_name = "FRAMES")]
        stack: Option<std::num::NonZeroU32>,
        /// Open a native window and present the canvas each frame.
        #[arg(long)]
        window: bool,
        /// Confine read_file/write_file/append_file/file_exists to the project directory.
        #[arg(long)]
        sandbox: bool,
        /// Print wall-clock and memory statistics after a successful run.
        #[arg(long)]
        stats: bool,
        /// Explicit sandbox root; implies --sandbox.
        #[arg(long, value_name = "DIR")]
        sandbox_root: Option<PathBuf>,
        /// Arguments passed to the program (`args()`); flags after FILE are kept.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        program_args: Vec<String>,
    },
    /// Check a source file without running it.
    Check {
        file: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Build a standalone executable or a .cortexc bytecode file.
    Build {
        source: Option<PathBuf>,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long, value_enum, default_value = "exe")]
        emit: BuildFormat,
        #[arg(long, hide = true)]
        bytecode: bool,
    },
    /// Create a new Cortex project.
    New {
        name: String,
        /// Template to scaffold: blank, cli, web, ai, robotics, game.
        #[arg(long, default_value = "blank", visible_alias = "template")]
        framework: String,
    },
    /// Manage packages from the bundled Cortex catalog.
    Pkg {
        #[command(subcommand)]
        command: PkgCommand,
    },
    /// Inspect and scaffold application frameworks.
    /// Manage application templates.
    #[command(alias = "template")]
    Framework {
        #[command(subcommand)]
        command: FrameworkCommand,
    },
    /// Manage and run project plugins.
    Plugin {
        #[command(subcommand)]
        command: PluginCommand,
    },
    /// Open a file in the pure editor core and render a frame.
    Code {
        file: PathBuf,
        /// Write the rendered frame as a PNG instead of printing a summary.
        #[arg(long, value_name = "FILE")]
        png: Option<PathBuf>,
        /// Enable soft wrapping in the rendered frame.
        #[arg(long)]
        wrap: bool,
    },
    /// Launch the Cortex IDE.
    #[command(alias = "studio")]
    Ide {
        /// Project directory to open.
        #[arg(long)]
        project: Option<PathBuf>,
        /// Local port for the IDE server.
        #[arg(long, default_value_t = 12001)]
        port: u16,
        /// Do not open the default browser.
        #[arg(long)]
        no_open: bool,
    },
    /// Run every `.cortex` file under `tests/`.
    Test {
        path: Option<PathBuf>,
        /// Only run tests whose path contains this text.
        #[arg(long)]
        filter: Option<String>,
        /// Print a machine-readable summary.
        #[arg(long)]
        json: bool,
        /// Stop after the first failure.
        #[arg(long)]
        fail_fast: bool,
        /// List discovered test files without running them.
        #[arg(long)]
        list: bool,
        /// Print per-test timings and a slowest-first summary.
        #[arg(long)]
        timing: bool,
        /// Exit successfully when no tests are discovered.
        #[arg(long)]
        allow_empty: bool,
        /// Wall-clock limit per test in seconds; 0 disables it.
        #[arg(long, default_value_t = 30, value_name = "SECS")]
        test_timeout: u64,
        /// Re-run the suite whenever a .cortex file changes (Ctrl-C to stop).
        #[arg(long)]
        watch: bool,
    },
    /// Diagnose the project and local Cortex installation.
    Doctor {
        path: Option<PathBuf>,
        /// Print a machine-readable report.
        #[arg(long)]
        json: bool,
        /// Exit non-zero when warnings are present.
        #[arg(long)]
        strict: bool,
    },
    /// Migrate a CharCoal project to Cortex.
    Migrate {
        /// File or directory to migrate (defaults to the current directory).
        path: Option<PathBuf>,
        /// Report changes without writing them.
        #[arg(long)]
        dry_run: bool,
        /// Write the migration report as JSON.
        #[arg(long, value_name = "FILE")]
        json: Option<PathBuf>,
    },
    /// Train, inspect and run Cortex language models.
    Ai {
        /// Execution device: auto, cpu, cuda:N or metal:N (also CORTEX_DEVICE).
        #[arg(long, global = true)]
        device: Option<String>,
        #[command(subcommand)]
        command: AiCommand,
    },
    /// Run a Debug Adapter Protocol server on stdin/stdout.
    Dap,
    /// Run a program under the breakpoint debugger.
    Debug {
        file: Option<PathBuf>,
        #[arg(long = "break")]
        breakpoints: Vec<u32>,
    },
    /// Format source files without changing program meaning.
    Fmt {
        path: Option<PathBuf>,
        #[arg(long)]
        check: bool,
        /// Re-indent with this many spaces per brace level (default 2).
        #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "2", value_name = "N")]
        indent: Option<usize>,
    },
    /// Report style issues; --fix applies whitespace-only formatting.
    Lint {
        path: Option<PathBuf>,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        fix: bool,
    },
    /// Run the language server on stdin/stdout.
    Lsp,
    /// Generate an Ed25519 release signing key pair.
    Keygen {
        /// Directory for cortex-signing.key and cortex-signing.pub.
        #[arg(long, default_value = ".")]
        out: PathBuf,
        #[arg(long)]
        force: bool,
    },
    /// Sign a release archive or package with an Ed25519 private key.
    Sign {
        file: PathBuf,
        #[arg(long, default_value = "cortex-signing.key")]
        key: PathBuf,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Verify an Ed25519 signature and its BLAKE3 checksum.
    Verify {
        file: PathBuf,
        #[arg(long)]
        signature: Option<PathBuf>,
        #[arg(long)]
        public_key: Option<PathBuf>,
    },
    /// Print the CLI and bytecode format versions.
    Version {
        #[arg(long)]
        json: bool,
    },
    /// Open the interactive terminal UI.
    #[command(alias = "tui")]
    Repl {
        /// Use the simple line-oriented REPL instead of the full-screen UI.
        #[arg(long)]
        plain: bool,
        /// Heap limit in bytes or with a k/m/g suffix (default 67108864).
        #[arg(long = "heap", value_name = "BYTES", value_parser = parse_byte_count)]
        heap: Option<usize>,
        /// Wall-clock limit per snippet in seconds (default: 30, 0 disables).
        #[arg(long, value_name = "SECS", conflicts_with = "no_timeout")]
        timeout: Option<u64>,
        /// Disable the default wall-clock limit.
        #[arg(long)]
        no_timeout: bool,
    },
}

#[derive(Subcommand)]
enum PkgCommand {
    /// List available packages and mark installed ones.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Search packages by name, category, or description.
    Search {
        query: String,
        #[arg(long)]
        json: bool,
    },
    /// Show package metadata.
    Info {
        name: String,
        #[arg(long)]
        json: bool,
    },
    /// Install one or more packages into the current project.
    Install {
        /// Package names to install (no names installs cortex.toml dependencies).
        #[arg(num_args = 0..)]
        names: Vec<String>,
        /// Registry index URL (defaults to CORTEX_REGISTRY).
        #[arg(long)]
        registry: Option<String>,
        /// Exact version to install from a registry.
        #[arg(long)]
        version: Option<String>,
        /// Reinstall packages that are already present.
        #[arg(long)]
        force: bool,
    },
    /// Remove a package from the current project.
    Remove { name: String },
    /// Recompute cortex.lock from the manifest.
    Update,
    /// Verify installed package files against cortex.lock.
    Verify {
        #[arg(long)]
        json: bool,
    },
    /// Sign an installed package file with an Ed25519 private key.
    Sign {
        name: String,
        #[arg(long)]
        key: PathBuf,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Trust an Ed25519 public key for package verification.
    Trust {
        key: PathBuf,
        /// Store the key in the user-level trust root instead of cortex.toml.
        #[arg(long)]
        global: bool,
    },
    /// Remove a trusted Ed25519 public key.
    Untrust {
        key: PathBuf,
        /// Remove the key from the user-level trust root instead of cortex.toml.
        #[arg(long)]
        global: bool,
    },
    /// List trusted package-signing keys.
    Keys {
        /// List the user-level trust root instead of cortex.toml.
        #[arg(long)]
        global: bool,
    },
}

#[derive(Subcommand)]
enum AiCommand {
    /// Train a decoder-only transformer on a UTF-8 text corpus.
    Train {
        text: PathBuf,
        #[arg(long, default_value = "model")]
        out: PathBuf,
        /// Vocabulary size; byte-level BPE requires at least 256.
        #[arg(long, default_value_t = 512)]
        vocab: usize,
        #[arg(long, default_value_t = 128)]
        hidden: usize,
        #[arg(long, default_value_t = 2)]
        layers: usize,
        #[arg(long, default_value_t = 4)]
        heads: usize,
        #[arg(long, default_value_t = 256)]
        max_seq: usize,
        #[arg(long, default_value_t = 512)]
        ffn: usize,
        #[arg(long, default_value_t = 200)]
        steps: usize,
        #[arg(long, default_value_t = 8)]
        batch: usize,
        #[arg(long, default_value_t = 64)]
        seq_len: usize,
        #[arg(long, default_value_t = 3e-4)]
        lr: f64,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long, default_value_t = 0.1)]
        validation_fraction: f32,
        #[arg(long, default_value_t = 1.0)]
        grad_clip: f64,
        #[arg(long, default_value_t = 0)]
        warmup: usize,
        #[arg(long, default_value_t = 0.1)]
        min_lr_ratio: f64,
        #[arg(long)]
        resume: bool,
        #[arg(long)]
        arabic_normalization: bool,
        #[arg(long)]
        json: bool,
    },
    /// Fine-tune an existing model. LoRA/QLoRA apply to Cortex checkpoints;
    /// Hugging Face checkpoints are fully fine-tuned (`--full` is implied).
    Finetune {
        #[arg(long, default_value = "model")]
        model: PathBuf,
        text: PathBuf,
        #[arg(long, default_value = "model-finetuned")]
        out: PathBuf,
        /// Dataset layout: text, instruction or chat.
        #[arg(long, default_value = "text")]
        format: String,
        #[arg(long, default_value_t = 200)]
        steps: usize,
        #[arg(long, default_value_t = 8)]
        batch: usize,
        #[arg(long, default_value_t = 64)]
        seq_len: usize,
        #[arg(long, default_value_t = 1e-4)]
        lr: f64,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long, default_value_t = 0.1)]
        validation_fraction: f32,
        #[arg(long, default_value_t = 1.0)]
        grad_clip: f64,
        #[arg(long, default_value_t = 0)]
        warmup: usize,
        #[arg(long, default_value_t = 0.1)]
        min_lr_ratio: f64,
        /// LoRA rank; use --full to update every weight instead.
        #[arg(long, default_value_t = 8)]
        lora_rank: usize,
        #[arg(long, default_value_t = 16.0)]
        lora_alpha: f32,
        #[arg(long)]
        full: bool,
        /// Quantize the base to 4 or 8 bits and train LoRA adapters on it.
        #[arg(long)]
        qlora_bits: Option<u8>,
        #[arg(long)]
        resume: bool,
        #[arg(long)]
        json: bool,
    },
    /// Improve a model from local documentation with self-training.
    SelfImprove {
        #[arg(long, default_value = "model")]
        model: PathBuf,
        docs: PathBuf,
        #[arg(long, default_value = "model-improved")]
        out: PathBuf,
        #[arg(long, default_value_t = 10)]
        steps: usize,
        #[arg(long, default_value_t = 1)]
        batch: usize,
        #[arg(long, default_value_t = 32)]
        seq_len: usize,
        #[arg(long, default_value_t = 1e-4)]
        lr: f64,
        #[arg(long, default_value_t = 8)]
        lora_rank: usize,
        #[arg(long, default_value_t = 16.0)]
        lora_alpha: f32,
        #[arg(long)]
        full: bool,
        #[arg(long)]
        qlora_bits: Option<u8>,
        #[arg(long, default_value_t = 1)]
        iterations: usize,
        #[arg(long, default_value_t = 200)]
        max_examples: usize,
        #[arg(long)]
        json: bool,
    },
    /// Chat with a local model, optionally grounded by a RAG index.
    Chat {
        #[arg(long, default_value = "model")]
        model: PathBuf,
        #[arg(long)]
        system: Option<String>,
        /// Prompt template: auto, simple, chatml or llama2.
        #[arg(long, default_value = "auto")]
        template: String,
        #[arg(long, default_value_t = 128)]
        max_new: usize,
        #[arg(long, default_value_t = 0.7)]
        temperature: f32,
        #[arg(long, default_value_t = 40)]
        top_k: usize,
        #[arg(long, default_value_t = 0.95)]
        top_p: f32,
        /// Divide positive logits of tokens already in the context by this factor.
        #[arg(long, default_value_t = 1.1)]
        repetition_penalty: f32,
        /// Forbid tokens that would complete an n-gram already present (0 = off).
        #[arg(long, default_value_t = 0)]
        no_repeat_ngram: usize,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long)]
        rag_index: Option<PathBuf>,
        #[arg(long)]
        embedding_model: Option<PathBuf>,
        #[arg(long, default_value_t = 4)]
        rag_top_k: usize,
        #[arg(long)]
        json: bool,
    },
    /// Weight-only post-training quantization of a Cortex checkpoint.
    Quantize {
        #[arg(long, default_value = "model")]
        model: PathBuf,
        #[arg(long, default_value = "model-q8")]
        out: PathBuf,
        #[arg(long, default_value_t = 8)]
        bits: u8,
        #[arg(long)]
        json: bool,
    },
    /// Evaluate a model on a UTF-8 text corpus.
    Eval {
        #[arg(long, default_value = "model")]
        model: PathBuf,
        text: PathBuf,
        #[arg(long, default_value_t = 8)]
        batch: usize,
        #[arg(long, default_value_t = 64)]
        seq_len: usize,
        #[arg(long)]
        json: bool,
    },
    /// Serve a model over a local HTTP inference API.
    Serve {
        #[arg(long, default_value = "model")]
        model: PathBuf,
        #[arg(long, default_value = "127.0.0.1:8080")]
        bind: String,
        #[arg(long)]
        api_key: Option<String>,
        #[arg(long, default_value_t = 1048576)]
        max_body: usize,
        #[arg(long, default_value_t = 65536)]
        max_prompt: usize,
        #[arg(long, default_value_t = 512)]
        max_new: usize,
        #[arg(long, default_value_t = 4)]
        concurrency: usize,
        #[arg(long, default_value_t = 120)]
        timeout_secs: u64,
        /// Optional embedding model directory for /v1/embeddings and /v1/rag.
        #[arg(long)]
        embedding_model: Option<PathBuf>,
        /// Optional RAG index for /v1/rag; requires --embedding-model.
        #[arg(long)]
        rag_index: Option<PathBuf>,
        /// Allow browser CORS from this origin; use `*` for any origin.
        #[arg(long)]
        cors_origin: Option<String>,
        /// PEM certificate chain for HTTPS.
        #[arg(long)]
        tls_cert: Option<PathBuf>,
        /// PEM private key for HTTPS.
        #[arg(long)]
        tls_key: Option<PathBuf>,
        /// Allow cleartext HTTP on a non-loopback address behind a TLS proxy.
        #[arg(long)]
        allow_cleartext: bool,
    },
    /// Generate text from a trained model.
    Generate {
        #[arg(long, default_value = "model")]
        model: PathBuf,
        prompt: String,
        #[arg(long, default_value_t = 64)]
        max_new: usize,
        #[arg(long, default_value_t = 0.8)]
        temperature: f32,
        #[arg(long, default_value_t = 40)]
        top_k: usize,
        #[arg(long, default_value_t = 0.95)]
        top_p: f32,
        /// Divide positive logits of tokens already in the context by this factor.
        #[arg(long, default_value_t = 1.1)]
        repetition_penalty: f32,
        /// Forbid tokens that would complete an n-gram already present (0 = off).
        #[arg(long, default_value_t = 0)]
        no_repeat_ngram: usize,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Stop generation when this string is produced; repeatable.
        #[arg(long = "stop")]
        stop: Vec<String>,
    },
    /// Train a bi-encoder embedding model on query/positive pairs.
    TrainEmbedding {
        pairs: PathBuf,
        #[arg(long, default_value = "embedding")]
        out: PathBuf,
        /// Vocabulary size; byte-level BPE requires at least 256.
        #[arg(long, default_value_t = 512)]
        vocab: usize,
        #[arg(long, default_value_t = 128)]
        hidden: usize,
        #[arg(long, default_value_t = 2)]
        layers: usize,
        #[arg(long, default_value_t = 4)]
        heads: usize,
        #[arg(long, default_value_t = 256)]
        max_seq: usize,
        #[arg(long, default_value_t = 512)]
        ffn: usize,
        #[arg(long, default_value_t = 200)]
        steps: usize,
        #[arg(long, default_value_t = 16)]
        batch: usize,
        #[arg(long, default_value_t = 2e-5)]
        lr: f64,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long, default_value_t = 0.1)]
        validation_fraction: f32,
        #[arg(long, default_value_t = 1.0)]
        grad_clip: f64,
        #[arg(long, default_value_t = 0)]
        warmup: usize,
        #[arg(long, default_value_t = 0.1)]
        min_lr_ratio: f64,
        #[arg(long, default_value_t = 0.05)]
        temperature: f64,
        #[arg(long)]
        resume: bool,
        #[arg(long)]
        arabic_normalization: bool,
        #[arg(long)]
        json: bool,
    },
    /// Embed text with a trained bi-encoder model.
    Embed {
        #[arg(long, default_value = "embedding")]
        model: PathBuf,
        text: String,
        #[arg(long)]
        json: bool,
    },
    /// Retrieval-augmented generation commands.
    Rag {
        #[command(subcommand)]
        command: RagCommand,
    },
    /// Hugging Face datasets and model downloads.
    Hf {
        #[command(subcommand)]
        command: HfCommand,
    },
    /// Run the portable CUDA, Metal, ROCm or WebGPU compute kernels.
    Gpu {
        /// Square matrix / row width used by the kernel smoke test.
        #[arg(long, default_value_t = 64)]
        size: usize,
        /// List the GPU backends compiled into this binary and exit.
        #[arg(long)]
        list: bool,
        #[arg(long)]
        json: bool,
    },
    /// Normalize Arabic text with the same rules used by tokenizer training.
    Normalize {
        text: String,
        #[arg(long)]
        json: bool,
    },
    /// Print token ids for a piece of text.
    Tokenize {
        #[arg(long, default_value = "model")]
        model: PathBuf,
        text: String,
        #[arg(long)]
        json: bool,
    },
    /// Print model configuration and parameter count.
    Inspect {
        #[arg(long, default_value = "model")]
        model: PathBuf,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Clone)]
enum RagCommand {
    /// Build a RAG vector index from a text corpus.
    Index {
        corpus: PathBuf,
        #[arg(long, default_value = "embedding")]
        embedding_model: PathBuf,
        #[arg(long, default_value = "corpus.rag")]
        out: PathBuf,
        #[arg(long, default_value_t = 800)]
        max_chars: usize,
        #[arg(long, default_value_t = 120)]
        overlap: usize,
        #[arg(long)]
        json: bool,
    },
    /// Add a corpus to an existing RAG index without re-embedding old chunks.
    Add {
        corpus: PathBuf,
        #[arg(long, default_value = "corpus.rag")]
        index: PathBuf,
        #[arg(long, default_value = "embedding")]
        embedding_model: PathBuf,
        #[arg(long, default_value_t = 800)]
        max_chars: usize,
        #[arg(long, default_value_t = 120)]
        overlap: usize,
        #[arg(long)]
        json: bool,
    },
    /// Search a RAG vector index without generating an answer.
    Search {
        #[arg(long, default_value = "corpus.rag")]
        index: PathBuf,
        #[arg(long, default_value = "embedding")]
        embedding_model: PathBuf,
        question: String,
        #[arg(long, default_value_t = 4)]
        top_k: usize,
        #[arg(long, default_value_t = 0.0)]
        min_score: f32,
        #[arg(long, default_value_t = 0.4)]
        lexical_weight: f32,
        #[arg(long)]
        json: bool,
    },
    /// Retrieve context and generate an answer with a decoder model.
    Query {
        #[arg(long, default_value = "corpus.rag")]
        index: PathBuf,
        #[arg(long, default_value = "embedding")]
        embedding_model: PathBuf,
        #[arg(long, default_value = "model")]
        generator_model: PathBuf,
        question: String,
        #[arg(long, default_value_t = 4)]
        top_k: usize,
        #[arg(long, default_value_t = 0.0)]
        min_score: f32,
        #[arg(long, default_value_t = 0.4)]
        lexical_weight: f32,
        #[arg(long, default_value_t = 4000)]
        max_context_chars: usize,
        #[arg(long, default_value_t = 64)]
        max_new: usize,
        #[arg(long, default_value_t = 0.8)]
        temperature: f32,
        #[arg(long, default_value_t = 40)]
        sample_top_k: usize,
        #[arg(long, default_value_t = 0.95)]
        top_p: f32,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Clone)]
enum HfCommand {
    /// List dataset configs and splits.
    Splits {
        dataset: String,
        #[arg(long)]
        json: bool,
    },
    /// Download dataset rows as JSONL text records.
    Dataset {
        dataset: String,
        #[arg(long)]
        config: Option<String>,
        #[arg(long, default_value = "train")]
        split: String,
        #[arg(long, default_value = "text")]
        text_column: String,
        #[arg(long, default_value = "query")]
        query_column: String,
        #[arg(long, default_value = "positive")]
        positive_column: String,
        #[arg(long, default_value_t = 1000)]
        limit: usize,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long, default_value = "jsonl")]
        format: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Download config, tokenizer and safetensors files from a model repo.
    Model {
        repo: String,
        #[arg(long, default_value = "model")]
        out: PathBuf,
        #[arg(long = "file")]
        files: Vec<String>,
        #[arg(long, default_value = "main")]
        revision: String,
        #[arg(long, default_value_t = 21_474_836_480)]
        max_bytes: u64,
        #[arg(long)]
        force: bool,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum FrameworkCommand {
    /// List built-in templates.
    List,
    /// Show template details.
    Info { name: String },
}

#[derive(Subcommand)]
enum PluginCommand {
    /// List available and configured plugins.
    List,
    /// Add a bundled plugin to the current project.
    Add { name: String },
    /// Remove a plugin from the current project.
    Remove { name: String },
    /// Run a hook (on_start, on_run, on_build) for enabled plugins.
    Run { hook: String },
}

const DEFAULT_RUN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

fn effective_timeout(
    timeout: Option<u64>,
    no_timeout: bool,
    defaults: &RunOptions,
) -> Option<std::time::Duration> {
    if no_timeout {
        return None;
    }
    match timeout
        .map(std::time::Duration::from_secs)
        .or(defaults.timeout)
    {
        Some(duration) if duration.is_zero() => None,
        Some(duration) => Some(duration),
        None => Some(DEFAULT_RUN_TIMEOUT),
    }
}

pub fn run_cli() -> i32 {
    match Cli::parse().command.unwrap_or(Command::Repl {
        plain: false,
        heap: None,
        timeout: None,
        no_timeout: false,
    }) {
        Command::Run {
            file,
            json,
            heap,
            timeout,
            no_timeout,
            stack,
            window,
            sandbox,
            sandbox_root,
            stats,
            program_args,
        } => {
            let source = resolve_source(file);
            if sandbox || sandbox_root.is_some() {
                let root = sandbox_root
                    .or_else(|| {
                        source.as_ref().ok().map(|path| {
                            Project::open(path)
                                .map(|project| project.root().to_path_buf())
                                .unwrap_or_else(|_| {
                                    path.parent()
                                        .filter(|parent| !parent.as_os_str().is_empty())
                                        .map(Path::to_path_buf)
                                        .unwrap_or_else(|| PathBuf::from("."))
                                })
                        })
                    })
                    .unwrap_or_else(|| PathBuf::from("."));
                cortex_vm::sandbox::set_root(root);
            }
            let defaults = RunOptions::from_env();
            let started = Instant::now();
            let code = run_file(
                source,
                json,
                RunOptions {
                    max_heap_bytes: heap.unwrap_or(defaults.max_heap_bytes),
                    args: program_args,
                    timeout: effective_timeout(timeout, no_timeout, &defaults),
                    max_call_depth: stack
                        .map_or(defaults.max_call_depth, |depth| depth.get() as usize),
                    timeout_hard: timeout.is_some() || defaults.timeout.is_some(),
                    stream_output: !json && !window,
                },
                window,
            );
            if stats && code == 0 {
                eprintln!(
                    "stats: wall_ms={} fuel=disabled (no instruction budget)",
                    started.elapsed().as_millis()
                );
            }
            code
        }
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
        Command::New { name, framework } => new_project(&name, &framework),
        Command::Pkg { command } => package_command(command),
        Command::Framework { command } => framework_command(command),
        Command::Plugin { command } => plugin_command(command),
        Command::Code { file, png, wrap } => run_code(file, png, wrap),
        Command::Ide {
            project,
            port,
            no_open,
        } => launch_ide(project, port, no_open),
        Command::Test {
            path,
            filter,
            json,
            fail_fast,
            list,
            timing,
            allow_empty,
            test_timeout,
            watch,
        } => {
            let timeout = (test_timeout > 0).then(|| std::time::Duration::from_secs(test_timeout));
            if watch {
                watch_tests(
                    path,
                    filter.as_deref(),
                    json,
                    fail_fast,
                    list,
                    timing,
                    allow_empty,
                    timeout,
                )
            } else {
                run_tests(
                    path,
                    filter.as_deref(),
                    json,
                    fail_fast,
                    list,
                    timing,
                    allow_empty,
                    timeout,
                )
            }
        }
        Command::Doctor { path, json, strict } => doctor(path, json, strict),
        Command::Migrate {
            path,
            dry_run,
            json,
        } => migrate::run(
            &path.unwrap_or_else(|| PathBuf::from(".")),
            dry_run,
            json.as_deref(),
        ),
        Command::Ai { device, command } => std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(move || ai_command(command, device))
            .map(|handle| handle.join().unwrap_or(1))
            .unwrap_or_else(|error| {
                eprintln!("cortex: cannot start AI worker: {error}");
                1
            }),
        Command::Dap => dap::run_stdio(),
        Command::Debug { file, breakpoints } => debug::run(file, breakpoints),
        Command::Fmt {
            path,
            check,
            indent,
        } => format_command(path, check, indent),
        Command::Lint { path, json, fix } => lint_command(path, json, fix),
        Command::Lsp => cortex_lsp::run_stdio(),
        Command::Keygen { out, force } => match sign::keygen(&out, force) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("cortex: {error}");
                1
            }
        },
        Command::Sign { file, key, output } => match sign::sign(&file, &key, output.as_deref()) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("cortex: {error}");
                1
            }
        },
        Command::Verify {
            file,
            signature,
            public_key,
        } => match sign::verify(&file, signature.as_deref(), public_key.as_deref()) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("cortex: {error}");
                1
            }
        },
        Command::Version { json } => print_version(json),
        Command::Repl {
            plain,
            heap,
            timeout,
            no_timeout,
        } => {
            let defaults = RunOptions::from_env();
            repl::start(
                plain,
                RunOptions {
                    max_heap_bytes: heap.unwrap_or(defaults.max_heap_bytes),
                    args: Vec::new(),
                    timeout: effective_timeout(timeout, no_timeout, &defaults),
                    max_call_depth: defaults.max_call_depth,
                    timeout_hard: timeout.is_some() || defaults.timeout.is_some(),
                    stream_output: false,
                },
            );
            0
        }
    }
}

fn print_version(json: bool) -> i32 {
    let version = env!("CARGO_PKG_VERSION");
    let format = cortex_bytecode::module::VERSION;
    let commit = option_env!("CORTEX_GIT_COMMIT").unwrap_or("unknown");
    let catalog = cortex_pkg::catalog_revision();
    if json {
        println!(
            "{{\"name\":\"cortex\",\"version\":\"{version}\",\"bytecode_format\":{format},\"commit\":\"{commit}\",\"catalog_revision\":\"{catalog}\"}}"
        );
    } else {
        println!("cortex {version} (bytecode format {format}, catalog {catalog}, commit {commit})");
    }
    0
}

fn resolve_source(path: Option<PathBuf>) -> Result<PathBuf, i32> {
    match path {
        Some(path) if path.is_dir() => project_entry(&path),
        Some(path) if path.is_file() => Ok(path),
        Some(path) => {
            eprintln!("cortex: cannot find {}", path.display());
            Err(1)
        }
        None => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            match find_root(&cwd) {
                Some(root) => project_entry(&root),
                None => {
                    let path = cwd.join("main.cortex");
                    if path.is_file() {
                        Ok(path)
                    } else {
                        eprintln!("cortex: cannot find {}", path.display());
                        Err(1)
                    }
                }
            }
        }
    }
}

fn project_entry(root: &Path) -> Result<PathBuf, i32> {
    if !root.join(MANIFEST_FILE).is_file() {
        let path = root.join("main.cortex");
        return if path.is_file() {
            Ok(path)
        } else {
            eprintln!("cortex: cannot find {}", path.display());
            Err(1)
        };
    }
    let manifest = match Manifest::load(root) {
        Ok(manifest) => manifest,
        Err(error) => {
            eprintln!("cortex: {error}");
            return Err(1);
        }
    };
    let entry = manifest.entry_path(root);
    if entry.is_file() {
        Ok(entry)
    } else {
        eprintln!("cortex: entry '{}' not found", entry.display());
        Err(1)
    }
}

fn read_source(path: &Path) -> Result<String, i32> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("cortex: {}: {error}", path.display());
            return Err(1);
        }
    };
    match String::from_utf8(bytes) {
        Ok(source) => Ok(source),
        Err(_) => {
            let diagnostic = Diagnostic::error(
                "CTX001",
                "source is not valid UTF-8",
                "الملف المصدر ليس بترميز UTF-8 صالح",
                cortex_syntax::Span {
                    source: 0,
                    start: 0,
                    end: 0,
                },
            );
            report(&[diagnostic], None, &path.display().to_string(), false);
            Err(1)
        }
    }
}

/// Prints one warning when a run reaches 80% of its wall-clock limit. The
/// thread exits immediately when the guard is dropped, so normal runs do not
/// wait for the timer.
struct TimeoutWarning {
    done: Arc<AtomicBool>,
}

impl TimeoutWarning {
    fn start(timeout: Option<Duration>) -> Self {
        let done = Arc::new(AtomicBool::new(false));
        if let Some(limit) = timeout.filter(|limit| !limit.is_zero()) {
            let flag = Arc::clone(&done);
            std::thread::spawn(move || {
                std::thread::sleep(limit.mul_f64(0.8));
                if !flag.load(Ordering::Relaxed) {
                    eprintln!(
                        "cortex: warning: 80% of the {}s timeout elapsed; pass --timeout SECS or --no-timeout to change it",
                        limit.as_secs_f64()
                    );
                }
            });
        }
        Self { done }
    }
}

impl Drop for TimeoutWarning {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Relaxed);
    }
}

fn run_file(path: Result<PathBuf, i32>, json: bool, mut options: RunOptions, window: bool) -> i32 {
    let path = match path {
        Ok(path) => path,
        Err(code) => return code,
    };
    options.stream_output = true;
    let _timeout_warning = TimeoutWarning::start(options.timeout);
    if window {
        return run_windowed(path, json, options);
    }
    let name = path.display().to_string();
    if path.extension().and_then(|extension| extension.to_str()) == Some("cortexc") {
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("cortex: {}: {error}", path.display());
                return 1;
            }
        };
        let module = match cortex_bytecode::deserialize(&bytes) {
            Ok(module) => module,
            Err(diagnostics) => return report(&diagnostics, None, &name, json),
        };
        return match run_module_stdin_with(module, options) {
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
        return match project.run_source_stdin_with(&source, &label, options) {
            Ok(result) => {
                print!("{}", result.output);
                0
            }
            Err(RunFailureOrProjectError::Project(error)) => {
                eprintln!("cortex: {error}");
                1
            }
            Err(RunFailureOrProjectError::Run(failure)) => {
                print!("{}", failure.output);
                report_located(&failure.diagnostics, project.root(), json)
            }
        };
    }
    let expanded = match expand_standalone_source(&source, &path) {
        Ok(expanded) => expanded,
        Err(error) => {
            eprintln!("cortex: {error}");
            return 1;
        }
    };
    match run_source_stdin_with(&expanded.source, &name, options) {
        Ok(result) => {
            print!("{}", result.output);
            0
        }
        Err(failure) => {
            print!("{}", failure.output);
            let root = path.parent().unwrap_or_else(|| std::path::Path::new("."));
            report_located(
                &locate_diagnostics(&expanded, &failure.diagnostics),
                root,
                json,
            )
        }
    }
}

fn run_windowed(path: PathBuf, json: bool, mut options: RunOptions) -> i32 {
    if !options.timeout_hard {
        options.timeout = None;
    }
    let name = path.display().to_string();
    if path.extension().and_then(|extension| extension.to_str()) == Some("cortexc") {
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("cortex: {}: {error}", path.display());
                return 1;
            }
        };
        let module = match cortex_bytecode::deserialize(&bytes) {
            Ok(module) => module,
            Err(diagnostics) => return report(&diagnostics, None, &name, json),
        };
        let host = Box::new(WindowHost::new(options.args.clone()));
        return match run_module_with_host(module, host, options) {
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
        let host = Box::new(WindowHost::new(options.args.clone()));
        return match project.run_source_with_host(&source, &label, host, options) {
            Ok(result) => {
                print!("{}", result.output);
                0
            }
            Err(RunFailureOrProjectError::Project(error)) => {
                eprintln!("cortex: {error}");
                1
            }
            Err(RunFailureOrProjectError::Run(failure)) => {
                print!("{}", failure.output);
                report_located(&failure.diagnostics, project.root(), json)
            }
        };
    }
    let expanded = match expand_standalone_source(&source, &path) {
        Ok(expanded) => expanded,
        Err(error) => {
            eprintln!("cortex: {error}");
            return 1;
        }
    };
    let host = Box::new(WindowHost::new(options.args.clone()));
    match run_source_with_host(&expanded.source, &name, host, options) {
        Ok(result) => {
            print!("{}", result.output);
            0
        }
        Err(failure) => {
            print!("{}", failure.output);
            let root = path.parent().unwrap_or_else(|| std::path::Path::new("."));
            report_located(
                &locate_diagnostics(&expanded, &failure.diagnostics),
                root,
                json,
            )
        }
    }
}

struct WindowHost {
    window: Option<minifb::Window>,
    closed: bool,
    args: Vec<String>,
    keys: Vec<minifb::Key>,
    pressed: Vec<minifb::Key>,
    mouse_x: f32,
    mouse_y: f32,
    buttons: [bool; 3],
    wheel: f32,
}

impl WindowHost {
    fn new(args: Vec<String>) -> Self {
        Self {
            window: None,
            closed: false,
            args,
            keys: Vec::new(),
            pressed: Vec::new(),
            mouse_x: 0.0,
            mouse_y: 0.0,
            buttons: [false; 3],
            wheel: 0.0,
        }
    }
}

fn key_of(name: &str) -> Option<minifb::Key> {
    use minifb::Key;
    Some(match name.to_ascii_lowercase().as_str() {
        "left" => Key::Left,
        "right" => Key::Right,
        "up" => Key::Up,
        "down" => Key::Down,
        "space" => Key::Space,
        "enter" | "return" => Key::Enter,
        "escape" | "esc" => Key::Escape,
        "tab" => Key::Tab,
        "backspace" => Key::Backspace,
        "delete" => Key::Delete,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" | "page_up" => Key::PageUp,
        "pagedown" | "page_down" => Key::PageDown,
        "shift" => Key::LeftShift,
        "ctrl" | "control" => Key::LeftCtrl,
        "alt" => Key::LeftAlt,
        "a" => Key::A,
        "b" => Key::B,
        "c" => Key::C,
        "d" => Key::D,
        "e" => Key::E,
        "f" => Key::F,
        "g" => Key::G,
        "h" => Key::H,
        "i" => Key::I,
        "j" => Key::J,
        "k" => Key::K,
        "l" => Key::L,
        "m" => Key::M,
        "n" => Key::N,
        "o" => Key::O,
        "p" => Key::P,
        "q" => Key::Q,
        "r" => Key::R,
        "s" => Key::S,
        "t" => Key::T,
        "u" => Key::U,
        "v" => Key::V,
        "w" => Key::W,
        "x" => Key::X,
        "y" => Key::Y,
        "z" => Key::Z,
        "0" => Key::Key0,
        "1" => Key::Key1,
        "2" => Key::Key2,
        "3" => Key::Key3,
        "4" => Key::Key4,
        "5" => Key::Key5,
        "6" => Key::Key6,
        "7" => Key::Key7,
        "8" => Key::Key8,
        "9" => Key::Key9,
        _ => return None,
    })
}

impl Host for WindowHost {
    fn write(&mut self, text: &str) {
        use std::io::Write;
        print!("{text}");
        let _ = std::io::stdout().flush();
    }

    fn read_line(&mut self, _prompt: &str) -> Option<String> {
        None
    }

    fn args(&self) -> Vec<String> {
        self.args.clone()
    }

    fn process_name(&self) -> Option<String> {
        std::env::args().next()
    }

    fn present(&mut self, pixels: &[u8], width: u32, height: u32) -> bool {
        if self.closed {
            return false;
        }
        if width == 0 || height == 0 {
            return true;
        }
        if self.window.is_none() {
            let options = minifb::WindowOptions {
                resize: false,
                ..Default::default()
            };
            match minifb::Window::new("Cortex", width as usize, height as usize, options) {
                Ok(window) => self.window = Some(window),
                Err(_) => {
                    self.closed = true;
                    return false;
                }
            }
        }
        let window = self.window.as_mut().unwrap();
        let buffer: Vec<u32> = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | p[2] as u32)
            .collect();
        if window
            .update_with_buffer(&buffer, width as usize, height as usize)
            .is_err()
        {
            self.closed = true;
            return false;
        }
        self.keys = window.get_keys();
        self.pressed = window.get_keys_pressed(minifb::KeyRepeat::No);
        if let Some((x, y)) = window.get_mouse_pos(minifb::MouseMode::Discard) {
            self.mouse_x = x;
            self.mouse_y = y;
        }
        self.buttons = [
            window.get_mouse_down(minifb::MouseButton::Left),
            window.get_mouse_down(minifb::MouseButton::Right),
            window.get_mouse_down(minifb::MouseButton::Middle),
        ];
        if let Some((_, y)) = window.get_scroll_wheel() {
            self.wheel = y;
        }
        if !window.is_open() {
            self.closed = true;
            return false;
        }
        true
    }

    fn window_open(&self) -> bool {
        !self.closed
    }

    fn key_down(&self, key: &str) -> bool {
        key_of(key)
            .map(|key| self.keys.contains(&key))
            .unwrap_or(false)
    }

    fn key_pressed(&self, key: &str) -> bool {
        key_of(key)
            .map(|key| self.pressed.contains(&key))
            .unwrap_or(false)
    }

    fn mouse_x(&self) -> f32 {
        self.mouse_x
    }

    fn mouse_y(&self) -> f32 {
        self.mouse_y
    }

    fn mouse_down(&self, button: u8) -> bool {
        self.buttons.get(button as usize).copied().unwrap_or(false)
    }

    fn mouse_wheel(&self) -> f32 {
        self.wheel
    }
}

fn check_file(path: Result<PathBuf, i32>, json: bool) -> i32 {
    let path = match path {
        Ok(path) => path,
        Err(code) => return code,
    };
    if path.extension().and_then(|extension| extension.to_str()) == Some("cortexc") {
        eprintln!("cortex: check expects a .cortex source file");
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
                eprintln!("cortex: {error}");
                1
            }
        };
    }
    let expanded = match expand_standalone_source(&source, &path) {
        Ok(expanded) => expanded,
        Err(error) => {
            eprintln!("cortex: {error}");
            return 1;
        }
    };
    let result = check_source(&expanded.source, &name);
    if result.diagnostics.is_empty() {
        return 0;
    }
    let located = locate_diagnostics(&expanded, &result.diagnostics);
    let root = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    report_located(&located, root, json)
}

fn run_code(file: PathBuf, png: Option<PathBuf>, wrap: bool) -> i32 {
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("cortex code: cannot read {}: {error}", file.display());
            return 1;
        }
    };
    let buffer = cortex_editor::Buffer::from_text(&text);
    let cursors = cortex_editor::CursorSet::new(0);
    let mut highlighter = cortex_editor::Highlighter::new();
    let view = cortex_editor::EditorView {
        wrap,
        ..cortex_editor::EditorView::default()
    };
    let frame = view.frame(
        &buffer,
        &cursors,
        &mut highlighter,
        cortex_editor::Theme::default(),
    );
    match png {
        Some(path) => {
            let Some((width, height, pixels)) = frame.render() else {
                eprintln!("cortex code: cannot create the frame surface");
                return 1;
            };
            if let Err(error) =
                image::save_buffer(&path, &pixels, width, height, image::ColorType::Rgba8)
            {
                eprintln!("cortex code: cannot write {}: {error}", path.display());
                return 1;
            }
            println!(
                "wrote {} ({}x{}, {} lines)",
                path.display(),
                width,
                height,
                buffer.len_lines()
            );
        }
        None => {
            println!(
                "{}: {} lines, {} draw ops (use --png FILE to render)",
                file.display(),
                buffer.len_lines(),
                frame.ops.len()
            );
        }
    }
    0
}

fn launch_ide(project: Option<PathBuf>, port: u16, no_open: bool) -> i32 {
    let root =
        project.unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let root = root.canonicalize().unwrap_or(root);
    let binary = std::env::var_os("CORTEX_IDE_BIN")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe().ok().and_then(|path| {
                let name = if cfg!(windows) {
                    "cortex-ide.exe"
                } else {
                    "cortex-ide"
                };
                path.parent().map(|parent| parent.join(name))
            })
        });
    let Some(binary) = binary.filter(|path| path.is_file()) else {
        eprintln!("cortex: cortex-ide binary not found; set CORTEX_IDE_BIN");
        return 1;
    };
    if !no_open {
        let url = format!("http://127.0.0.1:{port}");
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(600));
            let _ = open_browser(&url);
        });
    }
    let status = std::process::Command::new(binary)
        .env("CORTEX_IDE_PROJECT", &root)
        .env("CORTEX_IDE_PORT", port.to_string())
        .status();
    match status {
        Ok(status) if status.success() => 0,
        Ok(status) => status.code().unwrap_or(1),
        Err(error) => {
            eprintln!("cortex: cannot launch the IDE: {error}");
            1
        }
    }
}

fn open_browser(url: &str) -> std::io::Result<()> {
    if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).status()?;
    } else if cfg!(windows) {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .status()?;
    } else {
        std::process::Command::new("xdg-open").arg(url).status()?;
    }
    Ok(())
}

fn project_root() -> Result<PathBuf, i32> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    find_root(&cwd).ok_or_else(|| {
        eprintln!("cortex: not inside a project (missing {MANIFEST_FILE})");
        1
    })
}

fn list_catalog(json: bool) -> i32 {
    let records = cortex_pkg::catalog();
    if json {
        let packages: Vec<_> = records
            .iter()
            .map(|record| package_json(record, false))
            .collect();
        println!("{}", serde_json::json!({ "packages": packages }));
    } else {
        for record in &records {
            println!(
                "  {:<22} {:<8} {:<12} {}",
                record.name, record.version, record.category, record.description_ar
            );
        }
    }
    0
}

fn search_catalog_command(query: &str, json: bool, installed: &BTreeMap<String, String>) -> i32 {
    let results = cortex_pkg::search_catalog(query);
    if json {
        let packages: Vec<_> = results
            .iter()
            .map(|record| package_json(record, installed.contains_key(record.name)))
            .collect();
        println!(
            "{}",
            serde_json::json!({ "query": query, "packages": packages })
        );
    } else if results.is_empty() {
        println!("no packages matched '{query}'");
    } else {
        for record in results {
            println!(
                "{:<22} {:<12} {}",
                record.name, record.category, record.description_en
            );
        }
    }
    0
}

fn info_catalog_command(name: &str, json: bool, installed: &BTreeMap<String, String>) -> i32 {
    match cortex_pkg::info_catalog(name) {
        Some(record) => {
            if json {
                println!(
                    "{}",
                    package_json(&record, installed.contains_key(record.name))
                );
            } else {
                println!("name: {}", record.name);
                println!("version: {}", record.version);
                println!("category: {}", record.category);
                println!("description (ar): {}", record.description_ar);
                println!("description (en): {}", record.description_en);
                println!("installed: {}", installed.contains_key(record.name));
            }
            0
        }
        None => {
            eprintln!("cortex: package '{name}' is not in the catalog");
            1
        }
    }
}

fn package_json(record: &cortex_pkg::PackageRecord, installed: bool) -> serde_json::Value {
    serde_json::json!({
        "name": record.name,
        "version": record.version,
        "category": record.category,
        "description_ar": record.description_ar,
        "description_en": record.description_en,
        "installed": installed
    })
}

fn read_corpus(path: &Path) -> std::result::Result<String, String> {
    let content = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    if path.extension().and_then(|extension| extension.to_str()) != Some("jsonl") {
        return Ok(content);
    }
    let mut texts = Vec::new();
    for (line_number, line) in content.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let value: serde_json::Value = serde_json::from_str(line)
            .map_err(|error| format!("{} line {}: {error}", path.display(), line_number + 1))?;
        let text = value
            .get("text")
            .or_else(|| value.get("content"))
            .or_else(|| value.get("document"))
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| {
                format!(
                    "{} line {} has no text field",
                    path.display(),
                    line_number + 1
                )
            })?;
        if !text.trim().is_empty() {
            texts.push(text.to_string());
        }
    }
    if texts.is_empty() {
        return Err(format!("{} contains no text rows", path.display()));
    }
    Ok(texts.join("\n\n"))
}

fn ai_command(command: AiCommand, requested_device: Option<String>) -> i32 {
    use cortex_ai::{
        ChatTemplate, DataFormat, DeviceSpec, EmbeddingConfig, EmbeddingTrainConfig,
        FinetuneConfig, GenerateOptions, LoraConfig, ModelConfig, SearchOptions, SelfImproveConfig,
        TrainConfig, describe_model_on, embed_from_dir_on, evaluate_from_dir_on, finetune_hf,
        finetune_text_on, format_prompt, generate_completion_from_dir_on, generate_from_dir_on,
        is_trainable_hf, parse_embedding_pairs, quantize_dir, read_finetune_text,
        search_from_index_with_options, self_improve, tokenize_from_dir, train_embeddings,
        train_text_on, trim_completion,
    };

    let device_spec: std::result::Result<DeviceSpec, String> = match requested_device.as_deref() {
        Some(value) => value
            .parse::<DeviceSpec>()
            .map_err(|error| error.to_string()),
        None => DeviceSpec::from_env().map_err(|error| error.to_string()),
    };
    let resolve_device = || -> std::result::Result<cortex_ai::Device, String> {
        device_spec
            .as_ref()
            .map_err(|error| error.clone())?
            .resolve()
            .map_err(|error| error.to_string())
    };

    match command {
        AiCommand::Gpu { size, list, json } => {
            if list {
                let backends = cortex_gpu::compiled_backends();
                if json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "compiled_backends": backends
                        }))
                        .unwrap()
                    );
                } else {
                    println!("compiled GPU backends: {}", backends.join(", "));
                }
                return 0;
            }
            let requested = requested_device
                .clone()
                .or_else(|| std::env::var("CORTEX_DEVICE").ok())
                .unwrap_or_else(|| "cpu".into());
            let device = match requested.parse::<cortex_gpu::Device>() {
                Ok(device) => device,
                Err(error) => {
                    eprintln!("cortex ai gpu: {error}");
                    return 2;
                }
            };
            match cortex_gpu::run(&device, size) {
                Ok(report) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    } else {
                        println!(
                            "{} size={} vector_add={:.6} matmul={:.6} softmax={:.6} layer_norm={:.6} rms_norm={:.6} elapsed={}ms",
                            report.backend,
                            report.size,
                            report.vector_add,
                            report.matmul,
                            report.softmax,
                            report.layer_norm,
                            report.rms_norm,
                            report.elapsed_ms
                        );
                    }
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai gpu: {error}");
                    1
                }
            }
        }
        AiCommand::Train {
            text,
            out,
            vocab,
            hidden,
            layers,
            heads,
            max_seq,
            ffn,
            steps,
            batch,
            seq_len,
            lr,
            seed,
            validation_fraction,
            grad_clip,
            warmup,
            min_lr_ratio,
            resume,
            arabic_normalization,
            json,
        } => {
            let corpus = match read_corpus(&text) {
                Ok(corpus) => corpus,
                Err(error) => {
                    eprintln!("cortex ai: {error}");
                    return 1;
                }
            };
            let config = ModelConfig {
                vocab_size: vocab,
                hidden_size: hidden,
                num_layers: layers,
                num_heads: heads,
                max_seq_len: max_seq,
                intermediate_size: ffn,
                layer_norm_eps: 1e-5,
            };
            let train = TrainConfig {
                steps,
                batch_size: batch,
                seq_len,
                learning_rate: lr,
                seed,
                validation_fraction,
                grad_clip,
                warmup_steps: warmup,
                min_lr_ratio,
                resume,
                arabic_normalization,
            };
            let device = match resolve_device() {
                Ok(device) => device,
                Err(error) => {
                    eprintln!("cortex ai: {error}");
                    return 1;
                }
            };
            match train_text_on(&corpus, &out, config, &train, &device) {
                Ok(report) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    } else {
                        println!(
                            "trained {} steps on {} tokens ({} train / {} validation); parameters {}; final loss {:.4}; best train loss {:.4}; model {}",
                            report.steps,
                            report.tokens,
                            report.train_tokens,
                            report.validation_tokens,
                            report.parameters,
                            report.final_loss,
                            report.best_train_loss,
                            out.display()
                        );
                        if let Some(loss) = report.validation_loss {
                            println!(
                                "validation loss {:.4}; perplexity {:.2}{}",
                                loss,
                                report.validation_perplexity.unwrap_or(f64::NAN),
                                if report.resumed { "; resumed" } else { "" }
                            );
                        }
                    }
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai: training failed: {error}");
                    1
                }
            }
        }
        AiCommand::Finetune {
            model,
            text,
            out,
            format,
            steps,
            batch,
            seq_len,
            lr,
            seed,
            validation_fraction,
            grad_clip,
            warmup,
            min_lr_ratio,
            lora_rank,
            lora_alpha,
            full,
            qlora_bits,
            resume,
            json,
        } => {
            if full && qlora_bits.is_some() {
                eprintln!("cortex ai: --full and --qlora-bits cannot be combined");
                return 1;
            }
            let format = match DataFormat::parse(&format) {
                Ok(format) => format,
                Err(error) => {
                    eprintln!("cortex ai: {error}");
                    return 1;
                }
            };
            let corpus = match read_finetune_text(&text, format) {
                Ok(corpus) => corpus,
                Err(error) => {
                    eprintln!("cortex ai: {error}");
                    return 1;
                }
            };
            if is_trainable_hf(&model) {
                if !full {
                    eprintln!(
                        "cortex ai: LoRA adapters are available for Cortex checkpoints only; fine-tuning the Hugging Face model with --full instead"
                    );
                }
                if qlora_bits.is_some() {
                    eprintln!("cortex ai: QLoRA currently requires a Cortex checkpoint");
                    return 1;
                }
                let train = TrainConfig {
                    steps,
                    batch_size: batch,
                    seq_len,
                    learning_rate: lr,
                    seed,
                    validation_fraction,
                    grad_clip,
                    warmup_steps: warmup,
                    min_lr_ratio,
                    resume,
                    arabic_normalization: false,
                };
                return match finetune_hf(&corpus, &model, &out, &train) {
                    Ok(report) => {
                        if json {
                            println!("{}", serde_json::to_string_pretty(&report).unwrap());
                        } else {
                            println!(
                                "fine-tuned Hugging Face model for {} steps on {} tokens; parameters {}; final loss {:.4}; best train loss {:.4}; model {}",
                                report.steps,
                                report.tokens,
                                report.parameters,
                                report.final_loss,
                                report.best_train_loss,
                                out.display()
                            );
                        }
                        0
                    }
                    Err(error) => {
                        eprintln!("cortex ai: Hugging Face fine-tuning failed: {error}");
                        1
                    }
                };
            }
            let lora = (!full).then(|| LoraConfig {
                rank: lora_rank,
                alpha: lora_alpha,
                ..LoraConfig::default()
            });
            let config = FinetuneConfig {
                train: TrainConfig {
                    steps,
                    batch_size: batch,
                    seq_len,
                    learning_rate: lr,
                    seed,
                    validation_fraction,
                    grad_clip,
                    warmup_steps: warmup,
                    min_lr_ratio,
                    resume,
                    arabic_normalization: false,
                },
                lora,
                qlora_bits,
            };
            let device = match resolve_device() {
                Ok(device) => device,
                Err(error) => {
                    eprintln!("cortex ai: {error}");
                    return 1;
                }
            };
            match finetune_text_on(&corpus, &model, &out, &config, &device) {
                Ok(report) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    } else {
                        println!("{}", format_finetune_summary(&report, &out));
                        if let Some(bits) = report.quantized_bits {
                            println!("quantized base: {bits}-bit");
                        }
                        if let Some(loss) = report.validation_loss {
                            println!(
                                "validation loss {:.4}; perplexity {:.2}{}",
                                loss,
                                report.validation_perplexity.unwrap_or(f64::NAN),
                                if report.resumed { "; resumed" } else { "" }
                            );
                        }
                    }
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai: fine-tuning failed: {error}");
                    1
                }
            }
        }
        AiCommand::SelfImprove {
            model,
            docs,
            out,
            steps,
            batch,
            seq_len,
            lr,
            lora_rank,
            lora_alpha,
            full,
            qlora_bits,
            iterations,
            max_examples,
            json,
        } => {
            let hf = is_trainable_hf(&model);
            if hf && (!full || qlora_bits.is_some()) {
                eprintln!(
                    "cortex ai: Hugging Face self-improvement needs --full and does not support QLoRA yet"
                );
                return 1;
            }
            let config = SelfImproveConfig {
                train: TrainConfig {
                    steps,
                    batch_size: batch,
                    seq_len,
                    learning_rate: lr,
                    validation_fraction: 0.0,
                    ..TrainConfig::default()
                },
                lora: (!full).then(|| LoraConfig {
                    rank: lora_rank,
                    alpha: lora_alpha,
                    ..LoraConfig::default()
                }),
                qlora_bits,
                max_examples,
                iterations,
            };
            match self_improve(&model, &docs, &out, &config) {
                Ok(report) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    } else {
                        println!(
                            "self-improved with {} examples over {} iteration(s); parameters {}; trainable {}; final loss {:.4}; best train loss {:.4}; model {}",
                            report.examples,
                            report.iterations,
                            report.parameters,
                            report.trainable_parameters,
                            report.final_loss,
                            report.best_train_loss,
                            out.display()
                        );
                    }
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai: self-improvement failed: {error}");
                    1
                }
            }
        }
        AiCommand::Chat {
            model,
            system,
            template,
            max_new,
            temperature,
            top_k,
            top_p,
            repetition_penalty,
            no_repeat_ngram,
            seed,
            rag_index,
            embedding_model,
            rag_top_k,
            json,
        } => {
            let template = if template == "auto" {
                ChatTemplate::detect(&model)
            } else {
                match ChatTemplate::parse(&template) {
                    Ok(template) => template,
                    Err(error) => {
                        eprintln!("cortex ai: {error}");
                        return 1;
                    }
                }
            };
            if rag_index.is_some() && embedding_model.is_none() {
                eprintln!("cortex ai: --rag-index needs --embedding-model");
                return 1;
            }
            let options = GenerateOptions {
                max_new_tokens: max_new,
                temperature,
                top_k,
                top_p,
                seed,
                repetition_penalty,
                no_repeat_ngram,
                deadline: None,
                stop_sequences: match template {
                    ChatTemplate::ChatMl => vec!["<|im_end|>".into(), "<|im_start|>".into()],
                    ChatTemplate::Llama2 => vec!["[INST]".into(), "</s>".into()],
                    ChatTemplate::Simple => vec![
                        "<|user|>".into(),
                        "<|system|>".into(),
                        "<|assistant|>".into(),
                        "</s>".into(),
                    ],
                },
            };
            let system = system.unwrap_or_else(|| {
                "You are Cortex, a concise and helpful assistant. If you do not know, say so."
                    .into()
            });
            let device = match resolve_device() {
                Ok(device) => device,
                Err(error) => {
                    eprintln!("cortex ai: {error}");
                    return 1;
                }
            };
            let stdin = std::io::stdin();
            let interactive = std::io::IsTerminal::is_terminal(&stdin);
            let mut history: Vec<(String, String)> = Vec::new();
            for line in std::io::BufRead::lines(stdin.lock()) {
                let input = match line {
                    Ok(input) => input.trim().to_string(),
                    Err(error) => {
                        eprintln!("cortex ai: cannot read input: {error}");
                        return 1;
                    }
                };
                if input.is_empty() {
                    continue;
                }
                if matches!(input.as_str(), "/exit" | "/quit" | "exit" | "quit") {
                    break;
                }
                if interactive {
                    print!("cortex> ");
                    let _ = std::io::Write::flush(&mut std::io::stdout());
                }
                if let (Some(index), Some(embedding)) = (&rag_index, &embedding_model) {
                    let search = SearchOptions {
                        top_k: rag_top_k,
                        ..SearchOptions::default()
                    };
                    let hits =
                        match search_from_index_with_options(index, embedding, &input, &search) {
                            Ok(hits) => hits,
                            Err(error) => {
                                eprintln!("cortex ai: RAG search failed: {error}");
                                return 1;
                            }
                        };
                    let mut context = String::new();
                    for (position, hit) in hits.iter().enumerate() {
                        let excerpt: String = hit.text.chars().take(700).collect();
                        context.push_str(&format!(
                            "[{}] {} (chars {}..{})\n{}\n\n",
                            position + 1,
                            hit.source,
                            hit.start,
                            hit.end,
                            excerpt
                        ));
                    }
                    let rag_system = format!(
                        "{system}\nAnswer using only this context and cite sources as [1], [2]. Say you do not know if the context is insufficient.\n\nContext:\n{context}"
                    );
                    let prompt =
                        format_prompt(&[("user".into(), input)], Some(&rag_system), template);
                    match generate_completion_from_dir_on(&model, &prompt, &options, &device) {
                        Ok(text) => {
                            let answer = trim_completion(&text);
                            if json {
                                println!(
                                    "{}",
                                    serde_json::json!({
                                        "answer": answer,
                                        "sources": hits.iter().map(|hit| &hit.source).collect::<Vec<_>>(),
                                    })
                                );
                            } else {
                                println!("{answer}");
                            }
                        }
                        Err(error) => {
                            eprintln!("cortex ai: RAG chat generation failed: {error}");
                            return 1;
                        }
                    }
                    continue;
                }
                history.push(("user".into(), input));
                if history.len() > 12 {
                    history.drain(0..history.len() - 12);
                }
                let prompt = format_prompt(&history, Some(&system), template);
                match generate_completion_from_dir_on(&model, &prompt, &options, &device) {
                    Ok(text) => {
                        let answer = trim_completion(&text);
                        if json {
                            println!("{}", serde_json::json!({ "answer": answer }));
                        } else {
                            println!("{answer}");
                        }
                        history.push(("assistant".into(), answer));
                    }
                    Err(error) => {
                        eprintln!("cortex ai: chat generation failed: {error}");
                        return 1;
                    }
                }
            }
            0
        }
        AiCommand::Quantize {
            model,
            out,
            bits,
            json,
        } => match quantize_dir(&model, &out, bits) {
            Ok(report) => {
                if json {
                    println!("{}", serde_json::to_string_pretty(&report).unwrap());
                } else {
                    println!(
                        "quantized {} tensors to {}-bit; {:.1} MiB -> {:.1} MiB ({:.2}x); model {}",
                        report.tensors,
                        report.bits,
                        report.bytes_before as f64 / 1_048_576.0,
                        report.bytes_after as f64 / 1_048_576.0,
                        report.compression,
                        out.display()
                    );
                }
                0
            }
            Err(error) => {
                eprintln!("cortex ai: quantization failed: {error}");
                1
            }
        },
        AiCommand::Eval {
            model,
            text,
            batch,
            seq_len,
            json,
        } => {
            let corpus = match read_corpus(&text) {
                Ok(corpus) => corpus,
                Err(error) => {
                    eprintln!("cortex ai: {error}");
                    return 1;
                }
            };
            let device = match resolve_device() {
                Ok(device) => device,
                Err(error) => {
                    eprintln!("cortex ai: {error}");
                    return 1;
                }
            };
            match evaluate_from_dir_on(&model, &corpus, batch, seq_len, &device) {
                Ok(report) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    } else {
                        println!(
                            "loss {:.4}; perplexity {:.2}; {} tokens in {} windows",
                            report.loss, report.perplexity, report.tokens, report.windows
                        );
                    }
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai: evaluation failed: {error}");
                    1
                }
            }
        }
        AiCommand::Serve {
            model,
            bind,
            api_key,
            max_body,
            max_prompt,
            max_new,
            concurrency,
            timeout_secs,
            embedding_model,
            rag_index,
            cors_origin,
            tls_cert,
            tls_key,
            allow_cleartext,
        } => {
            let api_key = api_key.or_else(|| std::env::var("CORTEX_AI_API_KEY").ok());
            let config = cortex_ai::serve::ServeConfig {
                bind,
                api_key,
                max_body_bytes: max_body,
                max_prompt_bytes: max_prompt,
                max_new_tokens: max_new,
                concurrency,
                request_timeout: std::time::Duration::from_secs(timeout_secs),
                embedding_dir: embedding_model,
                rag_index,
                cors_origin,
                tls_cert,
                tls_key,
                allow_cleartext,
            };
            match cortex_ai::serve::serve(&model, config) {
                Ok(()) => 0,
                Err(error) => {
                    eprintln!("cortex ai: server failed: {error}");
                    1
                }
            }
        }
        AiCommand::Generate {
            model,
            prompt,
            max_new,
            temperature,
            top_k,
            top_p,
            repetition_penalty,
            no_repeat_ngram,
            seed,
            stop,
        } => {
            let options = GenerateOptions {
                max_new_tokens: max_new,
                temperature,
                top_k,
                top_p,
                seed,
                repetition_penalty,
                no_repeat_ngram,
                stop_sequences: stop,
                deadline: None,
            };
            let device = match resolve_device() {
                Ok(device) => device,
                Err(error) => {
                    eprintln!("cortex ai: {error}");
                    return 1;
                }
            };
            match generate_from_dir_on(&model, &prompt, &options, &device) {
                Ok(text) => {
                    println!("{text}");
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai: generation failed: {error}");
                    1
                }
            }
        }
        AiCommand::TrainEmbedding {
            pairs,
            out,
            vocab,
            hidden,
            layers,
            heads,
            max_seq,
            ffn,
            steps,
            batch,
            lr,
            seed,
            validation_fraction,
            grad_clip,
            warmup,
            min_lr_ratio,
            temperature,
            resume,
            arabic_normalization,
            json,
        } => {
            let content = match fs::read_to_string(&pairs) {
                Ok(content) => content,
                Err(error) => {
                    eprintln!("cortex ai: cannot read {}: {error}", pairs.display());
                    return 1;
                }
            };
            let pairs = match parse_embedding_pairs(&content) {
                Ok(pairs) => pairs,
                Err(error) => {
                    eprintln!("cortex ai: invalid embedding pairs: {error}");
                    return 1;
                }
            };
            let config = EmbeddingConfig::new(ModelConfig {
                vocab_size: vocab,
                hidden_size: hidden,
                num_layers: layers,
                num_heads: heads,
                max_seq_len: max_seq,
                intermediate_size: ffn,
                layer_norm_eps: 1e-5,
            });
            let train = EmbeddingTrainConfig {
                steps,
                batch_size: batch,
                learning_rate: lr,
                seed,
                validation_fraction,
                grad_clip,
                warmup_steps: warmup,
                min_lr_ratio,
                temperature,
                resume,
                arabic_normalization,
            };
            match train_embeddings(&pairs, &out, config, &train) {
                Ok(report) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    } else {
                        println!(
                            "trained embedding model on {} pairs ({} train / {} validation) for {} steps; parameters {}; final loss {:.4}; best train loss {:.4}; model {}",
                            report.pairs,
                            report.train_pairs,
                            report.validation_pairs,
                            report.steps,
                            report.parameters,
                            report.final_loss,
                            report.best_train_loss,
                            out.display()
                        );
                        if let Some(loss) = report.validation_loss {
                            println!("validation loss {loss:.4}");
                        }
                    }
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai: embedding training failed: {error}");
                    1
                }
            }
        }
        AiCommand::Embed { model, text, json } => {
            let device = match resolve_device() {
                Ok(device) => device,
                Err(error) => {
                    eprintln!("cortex ai: {error}");
                    return 1;
                }
            };
            match embed_from_dir_on(&model, &text, device) {
                Ok(vector) => {
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({ "dimension": vector.len(), "vector": vector })
                        );
                    } else {
                        println!(
                            "{}",
                            vector
                                .iter()
                                .map(|value| format!("{value:.6}"))
                                .collect::<Vec<_>>()
                                .join(" ")
                        );
                    }
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai: embedding failed: {error}");
                    1
                }
            }
        }
        AiCommand::Rag { command } => rag_command(command),
        AiCommand::Hf { command } => hf_command(command),
        AiCommand::Normalize { text, json } => {
            let normalized = cortex_ai::normalize_arabic(&text);
            if json {
                println!("{}", serde_json::json!({ "text": normalized }));
            } else {
                println!("{normalized}");
            }
            0
        }
        AiCommand::Tokenize { model, text, json } => match tokenize_from_dir(&model, &text) {
            Ok(ids) => {
                if json {
                    println!("{}", serde_json::json!({ "ids": ids }));
                } else {
                    let ids: Vec<String> = ids.iter().map(u32::to_string).collect();
                    println!("{}", ids.join(" "));
                }
                0
            }
            Err(error) => {
                eprintln!("cortex ai: tokenization failed: {error}");
                1
            }
        },
        AiCommand::Inspect { model, json } => {
            let device = match resolve_device() {
                Ok(device) => device,
                Err(error) => {
                    eprintln!("cortex ai: {error}");
                    return 1;
                }
            };
            match describe_model_on(&model, &device) {
                Ok(report) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    } else {
                        let config = &report["config"];
                        println!("model      {}", model.display());
                        println!("parameters {}", report["parameters"]);
                        println!("vocab_size {}", report["vocab_size"]);
                        println!("hidden     {}", config["hidden_size"]);
                        println!("layers     {}", config["num_layers"]);
                        println!("heads      {}", config["num_heads"]);
                        println!("max_seq    {}", config["max_seq_len"]);
                    }
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai: cannot inspect model: {error}");
                    1
                }
            }
        }
    }
}

fn rag_command(command: RagCommand) -> i32 {
    use cortex_ai::{
        ChunkOptions, GenerateOptions, RagOptions, SearchOptions, add_to_index_from_dir,
        index_from_dir, query_rag, search_from_index_with_options,
    };
    match command {
        RagCommand::Index {
            corpus,
            embedding_model,
            out,
            max_chars,
            overlap,
            json,
        } => {
            let options = ChunkOptions {
                max_chars,
                overlap_chars: overlap,
            };
            match index_from_dir(&corpus, &embedding_model, &out, &options) {
                Ok(index) => {
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({
                                "index": out,
                                "chunks": index.chunks.len(),
                                "dimension": index.dimension(),
                            })
                        );
                    } else {
                        println!(
                            "indexed {} chunks at {} dimensions into {}",
                            index.chunks.len(),
                            index.dimension(),
                            out.display()
                        );
                    }
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai: RAG indexing failed: {error}");
                    1
                }
            }
        }
        RagCommand::Add {
            corpus,
            index,
            embedding_model,
            max_chars,
            overlap,
            json,
        } => {
            let options = ChunkOptions {
                max_chars,
                overlap_chars: overlap,
            };
            match add_to_index_from_dir(&index, &corpus, &embedding_model, &options) {
                Ok((updated, added)) => {
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({
                                "index": index,
                                "added": added,
                                "chunks": updated.chunks.len(),
                                "dimension": updated.dimension(),
                            })
                        );
                    } else {
                        println!(
                            "added {} chunks; index now has {} chunks at {} dimensions",
                            added,
                            updated.chunks.len(),
                            updated.dimension()
                        );
                    }
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai: RAG add failed: {error}");
                    1
                }
            }
        }
        RagCommand::Search {
            index,
            embedding_model,
            question,
            top_k,
            min_score,
            lexical_weight,
            json,
        } => match search_from_index_with_options(
            &index,
            &embedding_model,
            &question,
            &SearchOptions {
                top_k,
                min_score,
                lexical_weight,
            },
        ) {
            Ok(hits) => {
                if json {
                    println!(
                        "{}",
                        serde_json::json!({ "question": question, "hits": hits })
                    );
                } else if hits.is_empty() {
                    println!("no chunks matched the question");
                } else {
                    for hit in hits {
                        println!(
                            "{:.4} {} [{}..{}]\n{}",
                            hit.score,
                            hit.source,
                            hit.start,
                            hit.end,
                            hit.text.lines().next().unwrap_or_default()
                        );
                    }
                }
                0
            }
            Err(error) => {
                eprintln!("cortex ai: RAG search failed: {error}");
                1
            }
        },
        RagCommand::Query {
            index,
            embedding_model,
            generator_model,
            question,
            top_k,
            min_score,
            lexical_weight,
            max_context_chars,
            max_new,
            temperature,
            sample_top_k,
            top_p,
            seed,
            json,
        } => {
            let options = RagOptions {
                top_k,
                min_score,
                lexical_weight,
                max_context_chars,
                generate: GenerateOptions {
                    max_new_tokens: max_new,
                    temperature,
                    top_k: sample_top_k,
                    top_p,
                    seed,
                    ..GenerateOptions::default()
                },
            };
            match query_rag(
                &index,
                &embedding_model,
                &generator_model,
                &question,
                &options,
            ) {
                Ok(answer) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&answer).unwrap());
                    } else {
                        println!("{}", answer.answer);
                        if !answer.sources.is_empty() {
                            println!("\nSources:");
                            for (position, source) in answer.sources.iter().enumerate() {
                                println!(
                                    "[{}] {} ({:.4})",
                                    position + 1,
                                    source.source,
                                    source.score
                                );
                            }
                        }
                    }
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai: RAG query failed: {error}");
                    1
                }
            }
        }
    }
}

fn hf_command(command: HfCommand) -> i32 {
    let client = cortex_ai::HfClient::new();
    match command {
        HfCommand::Splits { dataset, json } => match client.splits(&dataset) {
            Ok(splits) => {
                if json {
                    println!("{}", serde_json::to_string_pretty(&splits).unwrap());
                } else {
                    for split in splits {
                        println!("{:<32} {:<24} {}", split.dataset, split.config, split.split);
                    }
                }
                0
            }
            Err(error) => {
                eprintln!("cortex ai: Hugging Face splits failed: {error}");
                1
            }
        },
        HfCommand::Dataset {
            dataset,
            config,
            split,
            text_column,
            query_column,
            positive_column,
            limit,
            offset,
            format,
            out,
        } => {
            let config = match config {
                Some(config) => config,
                None => match client.splits(&dataset) {
                    Ok(splits) => match splits
                        .iter()
                        .find(|candidate| candidate.split == split)
                        .or_else(|| splits.first())
                    {
                        Some(split) => split.config.clone(),
                        None => {
                            eprintln!("cortex ai: dataset has no splits");
                            return 1;
                        }
                    },
                    Err(error) => {
                        eprintln!("cortex ai: Hugging Face splits failed: {error}");
                        return 1;
                    }
                },
            };
            let payload = match format.to_ascii_lowercase().as_str() {
                "jsonl" => {
                    client.dataset_jsonl(&dataset, &config, &split, &text_column, offset, limit)
                }
                "text" => client
                    .dataset_text(&dataset, &config, &split, &text_column, offset, limit)
                    .map(|texts| texts.join("\n\n")),
                "pairs" => client.dataset_pairs(
                    &dataset,
                    &config,
                    &split,
                    (&query_column, &positive_column),
                    offset,
                    limit,
                ),
                other => {
                    eprintln!(
                        "cortex ai: unsupported dataset format '{other}'; use jsonl, text or pairs"
                    );
                    return 1;
                }
            };
            match payload {
                Ok(payload) => {
                    if let Some(out) = out {
                        if let Some(parent) =
                            out.parent().filter(|parent| !parent.as_os_str().is_empty())
                            && let Err(error) = fs::create_dir_all(parent)
                        {
                            eprintln!("cortex ai: cannot create {}: {error}", parent.display());
                            return 1;
                        }
                        if let Err(error) = fs::write(&out, &payload) {
                            eprintln!("cortex ai: cannot write {}: {error}", out.display());
                            return 1;
                        }
                        println!(
                            "wrote {} bytes of {} to {}",
                            payload.len(),
                            format,
                            out.display()
                        );
                    } else {
                        print!("{payload}");
                    }
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai: Hugging Face dataset failed: {error}");
                    1
                }
            }
        }
        HfCommand::Model {
            repo,
            out,
            files,
            revision,
            max_bytes,
            force,
            json,
        } => {
            if let Ok(config) = client.model_config(&repo, &revision)
                && let Some(model_type) = config.get("model_type").and_then(|value| value.as_str())
                && !cortex_ai::is_supported_hf_model_type(model_type)
            {
                eprintln!(
                    "cortex ai: unsupported Hugging Face model type '{model_type}'; supported: llama, mistral, bert, xlm-roberta, distilbert"
                );
                return 1;
            }
            match client.download_model(&repo, &revision, &out, &files, force, max_bytes) {
                Ok(report) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    } else {
                        println!(
                            "downloaded {} file(s), {} bytes; skipped {}; destination {}",
                            report.files.len(),
                            report.bytes,
                            report.skipped.len(),
                            out.display()
                        );
                    }
                    0
                }
                Err(error) => {
                    eprintln!("cortex ai: Hugging Face model download failed: {error}");
                    1
                }
            }
        }
    }
}

fn package_command(command: PkgCommand) -> i32 {
    match &command {
        PkgCommand::Trust { key, global: true } => return trust_global(key),
        PkgCommand::Untrust { key, global: true } => return untrust_global(key),
        PkgCommand::Keys { global: true } => return list_global_keys(),
        _ => {}
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let root = match find_root(&cwd) {
        Some(root) => root,
        None => {
            return match &command {
                PkgCommand::List { json } => list_catalog(*json),
                PkgCommand::Search { query, json } => {
                    search_catalog_command(query, *json, &BTreeMap::new())
                }
                PkgCommand::Info { name, json } => {
                    info_catalog_command(name, *json, &BTreeMap::new())
                }
                _ => {
                    eprintln!("cortex: not inside a project (missing {MANIFEST_FILE})");
                    1
                }
            };
        }
    };
    let mut manager = match PackageManager::open(&root) {
        Ok(manager) => manager,
        Err(error) => {
            eprintln!("cortex: {error}");
            return 1;
        }
    };
    match command {
        PkgCommand::List { json } => {
            let installed = manager.installed();
            let records = manager.available();
            if json {
                let packages: Vec<_> = records
                    .iter()
                    .map(|record| package_json(record, installed.contains_key(record.name)))
                    .collect();
                println!("{}", serde_json::json!({ "packages": packages }));
            } else {
                for record in records {
                    let marker = if installed.contains_key(record.name) {
                        "*"
                    } else {
                        " "
                    };
                    println!(
                        "{marker} {:<22} {:<8} {:<12} {}",
                        record.name, record.version, record.category, record.description_ar
                    );
                }
            }
            0
        }
        PkgCommand::Search { query, json } => {
            search_catalog_command(&query, json, &manager.installed())
        }
        PkgCommand::Info { name, json } => info_catalog_command(&name, json, &manager.installed()),
        PkgCommand::Install {
            names,
            registry,
            version,
            force,
        } => {
            let registry = registry.or_else(|| std::env::var("CORTEX_REGISTRY").ok());
            if registry.is_none() && version.is_some() {
                eprintln!("cortex: --version requires --registry or CORTEX_REGISTRY");
                return 1;
            }
            if names.is_empty() {
                return match manager.update_lock() {
                    Ok(lockfile) => {
                        println!(
                            "installed {} dependency package(s) from {MANIFEST_FILE}",
                            lockfile.packages.len()
                        );
                        0
                    }
                    Err(error) => {
                        eprintln!("cortex: {error}");
                        1
                    }
                };
            }
            let registry_keys = if registry.is_some() {
                match resolve_trusted_keys(&manager) {
                    Ok(keys) => keys,
                    Err(error) => {
                        eprintln!("cortex: {error}");
                        return 1;
                    }
                }
            } else {
                Vec::new()
            };
            for name in &names {
                if !force && manager.installed().contains_key(name) {
                    println!("{name} is already installed; use --force to reinstall");
                    continue;
                }
                let installed = match &registry {
                    Some(url) => manager.install_from_registry_with_keys(
                        name,
                        version.as_deref(),
                        url,
                        &registry_keys,
                    ),
                    None => manager.install(name),
                };
                match installed {
                    Ok(result) => {
                        println!(
                            "installed {} {} -> {}",
                            result.name,
                            result.version,
                            result.path.display()
                        );
                    }
                    Err(error) => {
                        eprintln!("cortex: {error}");
                        return 1;
                    }
                }
            }
            0
        }
        PkgCommand::Remove { name } => match manager.remove(&name) {
            Ok(true) => {
                println!("removed {name}");
                0
            }
            Ok(false) => {
                println!("{name} is not installed");
                0
            }
            Err(error) => {
                eprintln!("cortex: {error}");
                1
            }
        },
        PkgCommand::Update => match manager.update_lock() {
            Ok(lockfile) => {
                println!(
                    "updated {LOCK_FILE} with {} packages",
                    lockfile.packages.len()
                );
                0
            }
            Err(error) => {
                eprintln!("cortex: {error}");
                1
            }
        },
        PkgCommand::Verify { json } => {
            let result = manager
                .verify_lock()
                .map_err(|error| error.to_string())
                .and_then(|verified| {
                    let keys = resolve_trusted_keys(&manager)?;
                    verify_package_signatures(&manager, &keys)
                        .map(|signed| (verified.len(), signed))
                });
            match result {
                Ok((packages, signed)) => {
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({ "ok": true, "packages": packages, "signed": signed })
                        );
                    } else {
                        println!("verified {packages} packages ({signed} signed)");
                    }
                    0
                }
                Err(error) => {
                    if json {
                        println!("{}", serde_json::json!({ "ok": false, "error": error }));
                    } else {
                        eprintln!("cortex: {error}");
                    }
                    1
                }
            }
        }
        PkgCommand::Sign { name, key, output } => {
            if !manager.installed().contains_key(&name) {
                eprintln!("cortex: package '{name}' is not installed");
                return 1;
            }
            let path = manager
                .root()
                .join("packages")
                .join(format!("{name}.cortex"));
            match sign::sign(&path, &key, output.as_deref()) {
                Ok(()) => 0,
                Err(error) => {
                    eprintln!("cortex: {error}");
                    1
                }
            }
        }
        PkgCommand::Trust { key, global } => {
            if global {
                return trust_global(&key);
            }
            let public = match sign::read_public_key(&key) {
                Ok(public) => public,
                Err(error) => {
                    eprintln!("cortex: {error}");
                    return 1;
                }
            };
            let mut manifest = manager.manifest().clone();
            if !manifest.trusted_keys.contains(&public) {
                manifest.trusted_keys.push(public.clone());
            }
            match manifest.save(manager.root()) {
                Ok(()) => {
                    println!("trusted {public}");
                    0
                }
                Err(error) => {
                    eprintln!("cortex: {error}");
                    1
                }
            }
        }
        PkgCommand::Untrust { key, global } => {
            if global {
                return untrust_global(&key);
            }
            let public = match sign::read_public_key(&key) {
                Ok(public) => public,
                Err(error) => {
                    eprintln!("cortex: {error}");
                    return 1;
                }
            };
            let mut manifest = manager.manifest().clone();
            let before = manifest.trusted_keys.len();
            manifest.trusted_keys.retain(|item| item != &public);
            if manifest.trusted_keys.len() == before {
                println!("{public} was not trusted");
                return 0;
            }
            match manifest.save(manager.root()) {
                Ok(()) => {
                    println!("untrusted {public}");
                    0
                }
                Err(error) => {
                    eprintln!("cortex: {error}");
                    1
                }
            }
        }
        PkgCommand::Keys { global } => {
            if global {
                return list_global_keys();
            }
            if manager.manifest().trusted_keys.is_empty() {
                println!("no trusted keys");
            } else {
                for key in &manager.manifest().trusted_keys {
                    println!("{key}");
                }
            }
            0
        }
    }
}

fn trust_global(key: &Path) -> i32 {
    let public = match sign::read_public_key(key) {
        Ok(public) => public,
        Err(error) => {
            eprintln!("cortex: {error}");
            return 1;
        }
    };
    let mut store = match TrustStore::load_default() {
        Ok(store) => store,
        Err(error) => {
            eprintln!("cortex: {error}");
            return 1;
        }
    };
    match store.add(&public) {
        Ok(true) => match store.save() {
            Ok(()) => {
                println!("trusted {public} in {}", store.path().display());
                0
            }
            Err(error) => {
                eprintln!("cortex: {error}");
                1
            }
        },
        Ok(false) => {
            println!("{public} is already trusted in {}", store.path().display());
            0
        }
        Err(error) => {
            eprintln!("cortex: {error}");
            1
        }
    }
}

fn untrust_global(key: &Path) -> i32 {
    let public = match sign::read_public_key(key) {
        Ok(public) => public,
        Err(error) => {
            eprintln!("cortex: {error}");
            return 1;
        }
    };
    let mut store = match TrustStore::load_default() {
        Ok(store) => store,
        Err(error) => {
            eprintln!("cortex: {error}");
            return 1;
        }
    };
    if !store.remove(&public) {
        println!("{public} was not trusted");
        return 0;
    }
    match store.save() {
        Ok(()) => {
            println!("untrusted {public} in {}", store.path().display());
            0
        }
        Err(error) => {
            eprintln!("cortex: {error}");
            1
        }
    }
}

fn list_global_keys() -> i32 {
    let store = match TrustStore::load_default() {
        Ok(store) => store,
        Err(error) => {
            eprintln!("cortex: {error}");
            return 1;
        }
    };
    if store.keys().is_empty() {
        println!("no trusted keys in {}", store.path().display());
    } else {
        for key in store.keys() {
            println!("{key}");
        }
    }
    0
}

fn resolve_trusted_keys(manager: &PackageManager) -> Result<Vec<String>, String> {
    if let Ok(raw) = std::env::var("CORTEX_TRUSTED_KEYS") {
        let keys = parse_keys(&raw).map_err(|error| error.to_string())?;
        if !keys.is_empty() {
            return Ok(keys);
        }
    }
    let store = TrustStore::load_default().map_err(|error| error.to_string())?;
    if store.keys().is_empty() {
        Ok(manager.manifest().trusted_keys.clone())
    } else {
        Ok(store.keys().to_vec())
    }
}

fn verify_package_signatures(manager: &PackageManager, keys: &[String]) -> Result<usize, String> {
    if keys.is_empty() {
        return Ok(0);
    }
    let mut signed = 0;
    for name in manager.manifest().dependencies.keys() {
        let path = manager
            .root()
            .join("packages")
            .join(format!("{name}.cortex"));
        let signature = sign::default_signature_path(&path);
        if !signature.is_file() {
            return Err(format!(
                "package '{name}' has no signature; run `cortex pkg sign {name} --key <private-key>`"
            ));
        }
        sign::verify_with_keys(&path, &signature, keys)
            .map_err(|error| format!("package '{name}': {error}"))?;
        signed += 1;
    }
    Ok(signed)
}

fn framework_command(command: FrameworkCommand) -> i32 {
    match command {
        FrameworkCommand::List => {
            for framework in frameworks() {
                println!(
                    "{:<12} {:<8} {}",
                    framework.name, framework.version, framework.description_ar
                );
            }
            0
        }
        FrameworkCommand::Info { name } => match framework(&name) {
            Some(framework) => {
                println!("name: {}", framework.name);
                println!("version: {}", framework.version);
                println!("description (ar): {}", framework.description_ar);
                println!("description (en): {}", framework.description_en);
                println!(
                    "dependencies: {}",
                    if framework.dependencies.is_empty() {
                        "none".to_string()
                    } else {
                        framework.dependencies.join(", ")
                    }
                );
                0
            }
            None => {
                eprintln!("cortex: framework '{name}' is not available");
                1
            }
        },
    }
}

fn plugin_command(command: PluginCommand) -> i32 {
    let root = match project_root() {
        Ok(root) => root,
        Err(code) => return code,
    };
    match command {
        PluginCommand::List => {
            let manifest = match Manifest::load(&root) {
                Ok(manifest) => manifest,
                Err(error) => {
                    eprintln!("cortex: {error}");
                    return 1;
                }
            };
            for plugin in plugins() {
                let configured = manifest
                    .plugins
                    .iter()
                    .find(|item| item.name == plugin.name);
                let marker = match configured {
                    Some(item) if item.enabled => "*",
                    Some(_) => "-",
                    None => " ",
                };
                println!(
                    "{marker} {:<10} {:<8} {}",
                    plugin.name, plugin.version, plugin.description_ar
                );
            }
            0
        }
        PluginCommand::Add { name } => match cortex_pkg::plugins::add_to_project(&root, &name) {
            Ok(spec) => {
                println!(
                    "added plugin {} -> {}",
                    spec.name,
                    spec.path.unwrap_or_default()
                );
                0
            }
            Err(error) => {
                eprintln!("cortex: {error}");
                1
            }
        },
        PluginCommand::Remove { name } => {
            match cortex_pkg::plugins::remove_from_project(&root, &name) {
                Ok(true) => {
                    println!("removed plugin {name}");
                    0
                }
                Ok(false) => {
                    println!("plugin {name} is not configured");
                    0
                }
                Err(error) => {
                    eprintln!("cortex: {error}");
                    1
                }
            }
        }
        PluginCommand::Run { hook } => run_plugin_hook(&root, &hook),
    }
}

fn run_plugin_hook(root: &Path, hook: &str) -> i32 {
    if !matches!(hook, "on_start" | "on_run" | "on_build") {
        eprintln!("cortex: unknown hook '{hook}'; expected on_start, on_run or on_build");
        return 1;
    }
    let manifest = match Manifest::load(root) {
        Ok(manifest) => manifest,
        Err(error) => {
            eprintln!("cortex: {error}");
            return 1;
        }
    };
    let enabled: Vec<_> = manifest
        .plugins
        .iter()
        .filter(|plugin| plugin.enabled)
        .collect();
    if enabled.is_empty() {
        println!("no enabled plugins");
        return 0;
    }
    let mut source = String::new();
    for plugin in &enabled {
        source.push_str(&format!("use {}\n", plugin.name));
    }
    for plugin in &enabled {
        source.push_str(&format!("{}_{}()\n", plugin.name, hook));
    }
    let project = match Project::open(root) {
        Ok(project) => project,
        Err(error) => {
            eprintln!("cortex: {error}");
            return 1;
        }
    };
    match project.run_source(&source, "<plugin>") {
        Ok(result) => {
            print!("{}", result.output);
            0
        }
        Err(RunFailureOrProjectError::Project(error)) => {
            eprintln!("cortex: {error}");
            1
        }
        Err(RunFailureOrProjectError::Run(failure)) => {
            print!("{}", failure.output);
            report_located(&failure.diagnostics, project.root(), false)
        }
    }
}

fn new_project(name: &str, framework_name: &str) -> i32 {
    let directory = Path::new(name);
    if name.trim().is_empty()
        || directory.is_absolute()
        || directory.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        eprintln!("cortex: project path must be relative and stay inside the current directory");
        return 1;
    }
    if let Ok(cwd) = std::env::current_dir().and_then(fs::canonicalize) {
        let mut ancestor = directory;
        while !ancestor.exists() {
            ancestor = match ancestor.parent() {
                Some(parent) if !parent.as_os_str().is_empty() => parent,
                _ => Path::new("."),
            };
        }
        if let Ok(canonical) = fs::canonicalize(ancestor)
            && !canonical.starts_with(&cwd)
        {
            eprintln!("cortex: project path must stay inside the current directory");
            return 1;
        }
    }
    if directory.exists() {
        eprintln!("cortex: '{}' already exists", directory.display());
        return 1;
    }
    let project_name = directory
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(name);
    if let Err(error) = scaffold(directory, project_name, framework_name) {
        eprintln!("cortex: {error}");
        return 1;
    }
    eprintln!(
        "Created {} with the {framework_name} template",
        directory.display()
    );
    if framework_name == "web" {
        eprintln!(
            "Next: cortex build {} --emit web",
            directory.join("main.cortex").display()
        );
    } else {
        eprintln!("Next: cortex run {}", directory.display());
    }
    0
}

#[allow(clippy::too_many_arguments)]
fn watch_tests(
    path: Option<PathBuf>,
    filter: Option<&str>,
    json: bool,
    fail_fast: bool,
    list: bool,
    timing: bool,
    allow_empty: bool,
    timeout: Option<std::time::Duration>,
) -> i32 {
    let root = path
        .as_ref()
        .map(|path| {
            if path.is_dir() {
                path.clone()
            } else {
                path.parent().unwrap_or(Path::new(".")).to_path_buf()
            }
        })
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let mut snapshot = watch_snapshot(&root);
    loop {
        run_tests(
            path.clone(),
            filter,
            json,
            fail_fast,
            list,
            timing,
            allow_empty,
            timeout,
        );
        eprintln!(
            "cortex: watching {} for changes (Ctrl-C to stop)",
            root.display()
        );
        loop {
            std::thread::sleep(std::time::Duration::from_millis(400));
            let next = watch_snapshot(&root);
            if next != snapshot {
                snapshot = next;
                break;
            }
        }
    }
}

fn watch_snapshot(root: &Path) -> Vec<(PathBuf, std::time::SystemTime, u64)> {
    let mut files = Vec::new();
    let _ = collect_source_files(root, &mut files);
    files.sort();
    files
        .into_iter()
        .filter_map(|path| {
            let metadata = fs::metadata(&path).ok()?;
            Some((path, metadata.modified().ok()?, metadata.len()))
        })
        .collect()
}

struct TestBlock {
    name: String,
    function: String,
}

/// Rewrites top-level `test "name" { ... }` blocks into ordinary functions.
/// Only the header line changes, so line numbers and the body stay intact.
fn extract_test_blocks(source: &str) -> (String, Vec<TestBlock>) {
    let mut output = String::with_capacity(source.len());
    let mut blocks = Vec::new();
    for segment in source.split_inclusive('\n') {
        let (line, ending) = match segment.strip_suffix('\n') {
            Some(line) => (
                line.strip_suffix('\r').unwrap_or(line),
                if line.ends_with('\r') { "\r\n" } else { "\n" },
            ),
            None => (segment, ""),
        };
        if let Some((name, header)) = parse_test_header(line) {
            let function = format!("__cortex_test_{}", blocks.len());
            output.push_str("func ");
            output.push_str(&function);
            output.push(' ');
            output.push_str(&line[header..]);
            output.push_str(ending);
            blocks.push(TestBlock { name, function });
        } else {
            output.push_str(segment);
        }
    }
    (output, blocks)
}

fn parse_test_header(line: &str) -> Option<(String, usize)> {
    let rest = line.strip_prefix("test")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim_start();
    let mut chars = rest.char_indices();
    let (_, quote) = chars.next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let mut name = String::new();
    let mut escaped = false;
    let mut close = None;
    for (index, ch) in chars {
        if escaped {
            name.push(match ch {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                other => other,
            });
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == quote {
            close = Some(index);
            break;
        } else {
            name.push(ch);
        }
    }
    let close = close?;
    let after = &rest[close + quote.len_utf8()..];
    let after = after.trim_start();
    let header = rest.len() - after.len();
    if !after.starts_with(['{', ':']) {
        return None;
    }
    let offset = line.len() - rest.len();
    Some((name, offset + header))
}

#[allow(clippy::too_many_arguments)]
fn run_tests(
    path: Option<PathBuf>,
    filter: Option<&str>,
    json: bool,
    fail_fast: bool,
    list: bool,
    timing: bool,
    allow_empty: bool,
    timeout: Option<std::time::Duration>,
) -> i32 {
    let started = Instant::now();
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
        if json {
            println!("{{\"passed\":0,\"failed\":0,\"tests\":[]}}");
        } else {
            println!(
                "no tests found in {}; create one with `cortex new --framework cli` or add a *_test.cortex file",
                tests_dir.display()
            );
        }
        return i32::from(!allow_empty);
    }
    let mut files = Vec::new();
    if let Err(error) = collect_coal_files(&tests_dir, &mut files) {
        eprintln!("cortex: {}: {error}", tests_dir.display());
        return 1;
    }
    files.sort();
    let selected: Vec<_> = files
        .iter()
        .filter(|file| {
            filter.is_none_or(|filter| {
                let relative = file
                    .strip_prefix(&root)
                    .unwrap_or(file)
                    .to_string_lossy()
                    .replace('\\', "/");
                relative.contains(filter)
                    || read_source(file).is_ok_and(|source| {
                        extract_test_blocks(&source)
                            .1
                            .iter()
                            .any(|block| block.name.contains(filter))
                    })
            })
        })
        .collect();
    if list {
        let mut tests = Vec::new();
        for file in &selected {
            let relative = file
                .strip_prefix(&root)
                .unwrap_or(file)
                .to_string_lossy()
                .replace('\\', "/");
            let blocks = read_source(file)
                .map(|source| extract_test_blocks(&source).1)
                .unwrap_or_default();
            if blocks.is_empty() {
                tests.push(relative);
            } else {
                for block in blocks {
                    tests.push(format!("{relative}::{}", block.name));
                }
            }
        }
        if json {
            println!("{}", serde_json::json!({ "tests": tests }));
        } else {
            for test in tests {
                println!("{test}");
            }
        }
        return 0;
    }
    if selected.is_empty() {
        if json {
            println!("{{\"passed\":0,\"failed\":0,\"tests\":[]}}");
        } else if let Some(filter) = filter {
            println!("0 tests matched \"{filter}\"");
        } else {
            println!(
                "no tests found in {}; create one with `cortex new --framework cli` or add a *_test.cortex file",
                tests_dir.display()
            );
        }
        return i32::from(!allow_empty);
    }

    let mut passed = 0;
    let mut failed = 0;
    let mut results = Vec::new();
    'files: for file in selected {
        let test_started = Instant::now();
        let relative = file
            .strip_prefix(&root)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        let source = match read_source(file) {
            Ok(source) => source,
            Err(_) => {
                if !json {
                    println!(
                        "test {relative} ... FAILED{}",
                        if timing {
                            format!(" ({:.1} ms)", test_started.elapsed().as_secs_f64() * 1000.0)
                        } else {
                            String::new()
                        }
                    );
                }
                results.push((
                    relative,
                    false,
                    test_started.elapsed().as_secs_f64() * 1000.0,
                ));
                failed += 1;
                if fail_fast {
                    break;
                }
                continue;
            }
        };
        let name = file.display().to_string();
        let options = RunOptions {
            timeout,
            timeout_hard: timeout.is_some(),
            ..RunOptions::default()
        };
        let (rewritten, blocks) = extract_test_blocks(&source);
        if !blocks.is_empty() {
            let mut matched = false;
            for block in &blocks {
                let test_name = format!("{relative}::{}", block.name);
                if filter.is_some_and(|filter| {
                    !relative.contains(filter)
                        && !block.name.contains(filter)
                        && !test_name.contains(filter)
                }) {
                    continue;
                }
                matched = true;
                let test_started = Instant::now();
                let run = Project::open(file).map(|project| {
                    let label = project.relative(file).display().to_string();
                    project
                        .run_source_function_with(
                            &rewritten,
                            &label,
                            &block.function,
                            options.clone(),
                        )
                        .map_err(|error| (error, project.root().to_path_buf()))
                });
                match run {
                    Ok(Ok(result)) => {
                        if !json && !result.output.is_empty() {
                            print!("{}", result.output);
                        }
                        if !json {
                            println!(
                                "test {test_name} ... ok{}",
                                if timing {
                                    format!(
                                        " ({:.1} ms)",
                                        test_started.elapsed().as_secs_f64() * 1000.0
                                    )
                                } else {
                                    String::new()
                                }
                            );
                        }
                        results.push((
                            test_name,
                            true,
                            test_started.elapsed().as_secs_f64() * 1000.0,
                        ));
                        passed += 1;
                    }
                    Ok(Err((RunFailureOrProjectError::Run(failure), root))) => {
                        let exit = failure.diagnostics.iter().find_map(|diagnostic| {
                            (diagnostic.diagnostic.code == cortex_vm::EXIT_CODE)
                                .then(|| {
                                    diagnostic.diagnostic.message_en.trim().parse::<i32>().ok()
                                })
                                .flatten()
                        });
                        if let Some(code) = exit {
                            if !json {
                                print!("{}", failure.output);
                                println!(
                                    "test {test_name} ... {}{}",
                                    if code == 0 { "ok" } else { "FAILED" },
                                    if timing {
                                        format!(
                                            " ({:.1} ms)",
                                            test_started.elapsed().as_secs_f64() * 1000.0
                                        )
                                    } else {
                                        String::new()
                                    }
                                );
                            }
                            results.push((
                                test_name,
                                code == 0,
                                test_started.elapsed().as_secs_f64() * 1000.0,
                            ));
                            if code == 0 {
                                passed += 1;
                            } else {
                                failed += 1;
                                if fail_fast {
                                    break 'files;
                                }
                            }
                            continue;
                        }
                        if !json {
                            print!("{}", failure.output);
                            println!(
                                "test {test_name} ... FAILED{}",
                                if timing {
                                    format!(
                                        " ({:.1} ms)",
                                        test_started.elapsed().as_secs_f64() * 1000.0
                                    )
                                } else {
                                    String::new()
                                }
                            );
                            diagnostics::print_located(&failure.diagnostics, &root);
                        }
                        results.push((
                            test_name,
                            false,
                            test_started.elapsed().as_secs_f64() * 1000.0,
                        ));
                        failed += 1;
                        if fail_fast {
                            break 'files;
                        }
                    }
                    Ok(Err((RunFailureOrProjectError::Project(error), _))) => {
                        if !json {
                            println!("test {test_name} ... FAILED");
                            eprintln!("cortex: {error}");
                        }
                        results.push((test_name, false, 0.0));
                        failed += 1;
                        if fail_fast {
                            break 'files;
                        }
                    }
                    Err(error) => {
                        if !json {
                            println!("test {test_name} ... FAILED");
                            eprintln!("cortex: {error}");
                        }
                        results.push((test_name, false, 0.0));
                        failed += 1;
                        if fail_fast {
                            break 'files;
                        }
                    }
                }
            }
            if matched {
                continue;
            }
        }
        let run = Project::open(file).map(|project| {
            let label = project.relative(file).display().to_string();
            project
                .run_source_stdin_with(&source, &label, options.clone())
                .map_err(|error| (error, project.root().to_path_buf()))
        });
        match run {
            Ok(Ok(result)) => {
                if !json && !result.output.is_empty() {
                    print!("{}", result.output);
                }
                if !json {
                    println!(
                        "test {relative} ... ok{}",
                        if timing {
                            format!(" ({:.1} ms)", test_started.elapsed().as_secs_f64() * 1000.0)
                        } else {
                            String::new()
                        }
                    );
                }
                results.push((
                    relative,
                    true,
                    test_started.elapsed().as_secs_f64() * 1000.0,
                ));
                passed += 1;
            }
            Ok(Err((RunFailureOrProjectError::Run(failure), root))) => {
                if let Some(exit) = failure
                    .diagnostics
                    .iter()
                    .find(|diagnostic| diagnostic.diagnostic.code == cortex_vm::EXIT_CODE)
                {
                    let code = exit
                        .diagnostic
                        .message_en
                        .trim()
                        .parse::<i32>()
                        .unwrap_or(1);
                    if !json {
                        print!("{}", failure.output);
                        println!(
                            "test {relative} ... {}{}",
                            if code == 0 { "ok" } else { "FAILED" },
                            if timing {
                                format!(
                                    " ({:.1} ms)",
                                    test_started.elapsed().as_secs_f64() * 1000.0
                                )
                            } else {
                                String::new()
                            }
                        );
                        if code != 0 {
                            eprintln!("cortex: test called exit({code})");
                        }
                    }
                    results.push((
                        relative,
                        code == 0,
                        test_started.elapsed().as_secs_f64() * 1000.0,
                    ));
                    if code == 0 {
                        passed += 1;
                    } else {
                        failed += 1;
                        if fail_fast {
                            break;
                        }
                    }
                    continue;
                }
                if !json {
                    print!("{}", failure.output);
                    println!(
                        "test {relative} ... FAILED{}",
                        if timing {
                            format!(" ({:.1} ms)", test_started.elapsed().as_secs_f64() * 1000.0)
                        } else {
                            String::new()
                        }
                    );
                    diagnostics::print_located(&failure.diagnostics, &root);
                }
                results.push((
                    relative,
                    false,
                    test_started.elapsed().as_secs_f64() * 1000.0,
                ));
                failed += 1;
                if fail_fast {
                    break;
                }
            }
            Ok(Err((RunFailureOrProjectError::Project(error), _))) => {
                if !json {
                    println!(
                        "test {relative} ... FAILED{}",
                        if timing {
                            format!(" ({:.1} ms)", test_started.elapsed().as_secs_f64() * 1000.0)
                        } else {
                            String::new()
                        }
                    );
                    eprintln!("cortex: {error}");
                }
                results.push((
                    relative,
                    false,
                    test_started.elapsed().as_secs_f64() * 1000.0,
                ));
                failed += 1;
                if fail_fast {
                    break;
                }
            }
            Err(_) => match cortex_runtime::run_source_stdin_with(&source, &name, options) {
                Ok(result) => {
                    if !json && !result.output.is_empty() {
                        print!("{}", result.output);
                    }
                    if !json {
                        println!(
                            "test {relative} ... ok{}",
                            if timing {
                                format!(
                                    " ({:.1} ms)",
                                    test_started.elapsed().as_secs_f64() * 1000.0
                                )
                            } else {
                                String::new()
                            }
                        );
                    }
                    results.push((
                        relative,
                        true,
                        test_started.elapsed().as_secs_f64() * 1000.0,
                    ));
                    passed += 1;
                }
                Err(failure) => {
                    let exit = failure
                        .diagnostics
                        .iter()
                        .find(|diagnostic| diagnostic.code == cortex_vm::EXIT_CODE)
                        .and_then(|diagnostic| diagnostic.message_en.trim().parse::<i32>().ok());
                    if let Some(code) = exit {
                        if !json {
                            print!("{}", failure.output);
                            println!(
                                "test {relative} ... {}{}",
                                if code == 0 { "ok" } else { "FAILED" },
                                if timing {
                                    format!(
                                        " ({:.1} ms)",
                                        test_started.elapsed().as_secs_f64() * 1000.0
                                    )
                                } else {
                                    String::new()
                                }
                            );
                            if code != 0 {
                                eprintln!("cortex: test called exit({code})");
                            }
                        }
                        results.push((
                            relative,
                            code == 0,
                            test_started.elapsed().as_secs_f64() * 1000.0,
                        ));
                        if code == 0 {
                            passed += 1;
                        } else {
                            failed += 1;
                            if fail_fast {
                                break;
                            }
                        }
                        continue;
                    }
                    if !json {
                        print!("{}", failure.output);
                        println!(
                            "test {relative} ... FAILED{}",
                            if timing {
                                format!(
                                    " ({:.1} ms)",
                                    test_started.elapsed().as_secs_f64() * 1000.0
                                )
                            } else {
                                String::new()
                            }
                        );
                        diagnostics::print(&failure.diagnostics, Some(&source), &name);
                    }
                    results.push((
                        relative,
                        false,
                        test_started.elapsed().as_secs_f64() * 1000.0,
                    ));
                    failed += 1;
                    if fail_fast {
                        break;
                    }
                }
            },
        }
    }
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    if json {
        let tests: Vec<_> = results
            .into_iter()
            .map(|(name, ok, duration_ms)| {
                serde_json::json!({
                    "name": name,
                    "status": if ok { "ok" } else { "failed" },
                    "duration_ms": duration_ms,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "passed": passed,
                "failed": failed,
                "duration_ms": elapsed_ms,
                "tests": tests,
            })
        );
    } else {
        println!("\n{passed} passed; {failed} failed in {elapsed_ms:.1} ms");
        if timing {
            let mut slowest = results;
            slowest.sort_by(|left, right| right.2.total_cmp(&left.2));
            for (name, ok, duration_ms) in slowest.iter().take(10) {
                let status = if *ok { "ok" } else { "FAILED" };
                println!("{duration_ms:>8.1} ms  {status:<6} {name}");
            }
        }
    }
    i32::from(failed > 0)
}

fn doctor(path: Option<PathBuf>, json: bool, strict: bool) -> i32 {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let target = path.unwrap_or_else(|| cwd.clone());
    let start = if target.is_dir() {
        target
    } else {
        target
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| cwd.clone())
    };
    let root = find_root(&start).unwrap_or(start);
    let mut checks: Vec<(&str, &str, String)> = Vec::new();
    checks.push(("version", "ok", env!("CARGO_PKG_VERSION").into()));

    let manifest = match Manifest::load(&root) {
        Ok(manifest) => {
            checks.push((
                "manifest",
                "ok",
                format!("{MANIFEST_FILE} ({})", manifest.name),
            ));
            let entry = manifest.entry_path(&root);
            if entry.is_file() {
                checks.push(("entry", "ok", entry.display().to_string()));
            } else {
                checks.push(("entry", "error", format!("missing {}", entry.display())));
            }
            for name in manifest.dependencies.keys() {
                let flat = root.join("packages").join(format!("{name}.cortex"));
                let nested = root
                    .join("packages")
                    .join(name.replace('.', "/"))
                    .join("main.cortex");
                if flat.is_file() || nested.is_file() {
                    checks.push(("dependency", "ok", name.clone()));
                } else {
                    checks.push((
                        "dependency",
                        "error",
                        format!("missing {name}; run `cortex pkg update`"),
                    ));
                }
            }
            Some(manifest)
        }
        Err(error) => {
            checks.push(("manifest", "error", error.to_string()));
            None
        }
    };

    let lock = root.join(LOCK_FILE);
    if lock.is_file() {
        match PackageManager::open(&root) {
            Ok(manager) => match manager.verify_lock() {
                Ok(verified) => {
                    checks.push((
                        "lockfile",
                        "ok",
                        format!("{} package(s) verified", verified.len()),
                    ));
                    match resolve_trusted_keys(&manager)
                        .and_then(|keys| verify_package_signatures(&manager, &keys))
                    {
                        Ok(signed) if signed > 0 => {
                            checks.push(("signatures", "ok", format!("{signed} package(s) signed")))
                        }
                        Ok(_) => checks.push((
                            "signatures",
                            "warn",
                            "no trusted keys; package signatures are not enforced".into(),
                        )),
                        Err(error) => checks.push(("signatures", "error", error)),
                    }
                }
                Err(error) => checks.push(("lockfile", "error", error.to_string())),
            },
            Err(error) => checks.push(("lockfile", "error", error.to_string())),
        }
    } else {
        checks.push((
            "lockfile",
            "warn",
            "no lockfile; run `cortex pkg update`".into(),
        ));
    }

    if manifest.is_some() {
        let tests = root.join("tests");
        if tests.is_dir() {
            checks.push(("tests", "ok", tests.display().to_string()));
        } else {
            checks.push(("tests", "warn", "no tests directory".into()));
        }
        let packages = root.join("packages");
        if packages.is_dir() {
            checks.push(("packages", "ok", packages.display().to_string()));
        } else {
            checks.push(("packages", "warn", "no packages directory".into()));
        }
    }

    let warnings = checks
        .iter()
        .filter(|(_, status, _)| *status == "warn")
        .count();
    let errors = checks.iter().any(|(_, status, _)| *status == "error");
    let ok = !errors && !(strict && warnings > 0);
    if json {
        let checks: Vec<_> = checks
            .into_iter()
            .map(|(name, status, detail)| {
                serde_json::json!({ "name": name, "status": status, "detail": detail })
            })
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "root": root.display().to_string(),
                "ok": ok,
                "warnings": warnings,
                "strict": strict,
                "checks": checks
            })
        );
    } else {
        println!("Cortex doctor\nroot: {}", root.display());
        for (name, status, detail) in checks {
            println!("[{status}] {name}: {detail}");
        }
        let summary = if errors {
            "fix the errors above".to_string()
        } else if strict && warnings > 0 {
            "warnings treated as errors (--strict)".to_string()
        } else if warnings > 0 {
            format!("all checks passed ({warnings} warnings)")
        } else {
            "all checks passed".to_string()
        };
        println!("\n{summary}");
    }
    i32::from(!ok)
}

fn source_files(path: Option<PathBuf>) -> Result<Vec<PathBuf>, i32> {
    let target = match path {
        Some(path) => path,
        None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    };
    if target.is_file() {
        return Ok(vec![target]);
    }
    if !target.is_dir() {
        eprintln!("cortex: cannot find {}", target.display());
        return Err(1);
    }
    let mut files = Vec::new();
    if let Err(error) = collect_source_files(&target, &mut files) {
        eprintln!("cortex: {}: {error}", target.display());
        return Err(1);
    }
    files.sort();
    Ok(files)
}

fn collect_source_files(directory: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            let name = entry.file_name();
            if matches!(
                name.to_str(),
                Some("packages" | "plugins" | "target" | ".git" | "node_modules")
            ) {
                continue;
            }
            collect_source_files(&path, files)?;
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("cortex") {
            files.push(path);
        }
    }
    Ok(())
}

fn syntax_diagnostics(source: &str) -> Vec<Diagnostic> {
    let lexed = cortex_syntax::lex(source, 0);
    let mut diagnostics = lexed.diagnostics;
    let parsed = cortex_syntax::parse(lexed.tokens, 0);
    diagnostics.extend(parsed.diagnostics);
    diagnostics
}

fn format_command(path: Option<PathBuf>, check: bool, indent: Option<usize>) -> i32 {
    let files = match source_files(path) {
        Ok(files) => files,
        Err(code) => return code,
    };
    if files.is_empty() {
        println!("no .cortex files found");
        return 0;
    }
    let mut changed = 0;
    let mut failed = false;
    for file in files {
        let source = match read_source(&file) {
            Ok(source) => source,
            Err(code) => return code,
        };
        let syntax = syntax_diagnostics(&source);
        if !syntax.is_empty() {
            report(&syntax, Some(&source), &file.display().to_string(), false);
            failed = true;
            continue;
        }
        let formatted = match indent {
            Some(width) => cortex_syntax::reindent_source(&format::format_source(&source), width),
            None => format::format_source(&source),
        };
        if formatted == source {
            continue;
        }
        changed += 1;
        if check {
            println!("would format {}", file.display());
        } else if let Err(error) = fs::write(&file, formatted) {
            eprintln!("cortex: {}: {error}", file.display());
            return 1;
        } else {
            println!("formatted {}", file.display());
        }
    }
    if failed {
        return 1;
    }
    if check && changed > 0 {
        eprintln!("{changed} file(s) need formatting");
        return 1;
    }
    0
}

fn lint_command(path: Option<PathBuf>, json: bool, fix: bool) -> i32 {
    let files = match source_files(path) {
        Ok(files) => files,
        Err(code) => return code,
    };
    let mut reported = Vec::new();
    let mut count = 0;
    for file in files {
        let mut source = match read_source(&file) {
            Ok(source) => source,
            Err(code) => return code,
        };
        if fix && syntax_diagnostics(&source).is_empty() {
            let formatted = format::format_source(&source);
            if formatted != source {
                if let Err(error) = fs::write(&file, &formatted) {
                    eprintln!("cortex: {}: {error}", file.display());
                    return 1;
                }
                source = formatted;
            }
        }
        let name = file.display().to_string();
        let diagnostics = if let Ok(project) = Project::open(&file) {
            let label = project.relative(&file).display().to_string();
            match project.check_source(&source, &label) {
                Ok(diagnostics) => diagnostics,
                Err(error) => {
                    reported.push(serde_json::json!({
                        "file": name,
                        "line": 1,
                        "column": 1,
                        "code": "CTX203",
                        "message": error.to_string()
                    }));
                    count += 1;
                    continue;
                }
            }
        } else {
            let expanded = match expand_standalone_source(&source, &file) {
                Ok(expanded) => expanded,
                Err(error) => {
                    reported.push(serde_json::json!({
                        "file": name,
                        "line": 1,
                        "column": 1,
                        "code": "CTX203",
                        "message": error.to_string()
                    }));
                    count += 1;
                    continue;
                }
            };
            let checked = check_source(&expanded.source, &name);
            locate_diagnostics(&expanded, &checked.diagnostics)
        };
        for diagnostic in diagnostics {
            reported.push(serde_json::json!({
                "file": diagnostic.file,
                "line": diagnostic.line,
                "column": diagnostic.column,
                "code": diagnostic.diagnostic.code,
                "message": diagnostic.diagnostic.message_en
            }));
            count += 1;
        }
        for issue in format::lint_source(&source) {
            reported.push(serde_json::json!({
                "file": name,
                "line": issue.line,
                "column": issue.column,
                "code": issue.code,
                "message": issue.message
            }));
            count += 1;
        }
    }
    if json {
        match serde_json::to_string(&reported) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("cortex: {error}");
                return 1;
            }
        }
    } else {
        for issue in &reported {
            println!(
                "{}:{}:{}: {} {}",
                issue["file"].as_str().unwrap_or_default(),
                issue["line"].as_u64().unwrap_or_default(),
                issue["column"].as_u64().unwrap_or_default(),
                issue["code"].as_str().unwrap_or_default(),
                issue["message"].as_str().unwrap_or_default()
            );
        }
    }
    i32::from(count > 0)
}

fn collect_coal_files(directory: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            collect_coal_files(&path, files)?;
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("cortex") {
            files.push(path);
        }
    }
    Ok(())
}

fn report_located(diagnostics: &[LocatedDiagnostic], root: &Path, json: bool) -> i32 {
    if let Some(exit) = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.diagnostic.code == cortex_vm::EXIT_CODE)
    {
        return exit.diagnostic.message_en.trim().parse().unwrap_or(1);
    }
    if json {
        let entries: Vec<_> = diagnostics
            .iter()
            .map(|diagnostic| {
                serde_json::json!({
                    "code": diagnostic.diagnostic.code,
                    "severity": diagnostic.diagnostic.severity,
                    "message_en": diagnostic.diagnostic.message_en,
                    "message_ar": diagnostic.diagnostic.message_ar,
                    "span": diagnostic.diagnostic.span,
                    "line": diagnostic.line,
                    "column": diagnostic.column,
                    "hint": diagnostic.diagnostic.hint,
                })
            })
            .collect();
        match serde_json::to_string(&entries) {
            Ok(text) => println!("{text}"),
            Err(error) => eprintln!("cortex: {error}"),
        }
    } else {
        diagnostics::print_located(diagnostics, root);
    }
    1
}

fn report(diagnostics: &[Diagnostic], source: Option<&str>, name: &str, json: bool) -> i32 {
    if let Some(exit) = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == cortex_vm::EXIT_CODE)
    {
        return exit.message_en.trim().parse().unwrap_or(1);
    }
    if json {
        match serde_json::to_string(diagnostics) {
            Ok(text) => println!("{text}"),
            Err(error) => eprintln!("cortex: {error}"),
        }
    } else {
        diagnostics::print(diagnostics, source, name);
    }
    1
}

/// Exits quietly when stdout is closed early (for example `cortex pkg list | head`).
/// Routes SIGINT through the VM when the program registered `at_exit`
/// cleanup. Without a hook the old immediate-exit behaviour is preserved.
pub fn install_interrupt_handler() {
    let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    if !cortex_vm::install_interrupt_flag(flag.clone()) {
        return;
    }
    #[cfg(unix)]
    {
        let Ok(mut signals) = signal_hook::iterator::Signals::new([signal_hook::consts::SIGINT])
        else {
            return;
        };
        std::thread::spawn(move || {
            for _ in signals.forever() {
                if cortex_vm::has_exit_hooks() {
                    flag.store(true, std::sync::atomic::Ordering::Relaxed);
                } else {
                    std::process::exit(130);
                }
            }
        });
    }
    // Windows has no signal_hook iterator; the flag stays unset and the
    // default console handler keeps its behaviour.
    #[cfg(not(unix))]
    {
        let _ = flag;
    }
}

pub fn install_broken_pipe_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if is_broken_pipe(info.payload()) {
            std::process::exit(0);
        }
        // `show` is block-buffered; flush it so output before a panic survives.
        let _ = std::io::Write::flush(&mut std::io::stdout());
        default(info);
    }));
}

fn is_broken_pipe(payload: &(dyn std::any::Any + Send)) -> bool {
    if let Some(text) = payload.downcast_ref::<String>() {
        return text.contains("Broken pipe");
    }
    if let Some(text) = payload.downcast_ref::<&str>() {
        return text.contains("Broken pipe");
    }
    false
}

fn format_finetune_summary(report: &cortex_ai::FinetuneReport, out: &Path) -> String {
    format!(
        "fine-tuned {} steps on {} tokens; base parameters {}; LoRA {}; total {}; final loss {:.4}; best train loss {:.4}; model {}",
        report.steps,
        report.tokens,
        report.base_parameters,
        report.lora_parameters,
        report.parameters,
        report.final_loss,
        report.best_train_loss,
        out.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_timeout_defaults_to_thirty_seconds() {
        let defaults = RunOptions::default();
        assert_eq!(
            effective_timeout(None, false, &defaults),
            Some(std::time::Duration::from_secs(30))
        );
        assert_eq!(effective_timeout(Some(0), false, &defaults), None);
        assert_eq!(effective_timeout(None, true, &defaults), None);
        assert_eq!(
            effective_timeout(Some(5), false, &defaults),
            Some(std::time::Duration::from_secs(5))
        );
    }

    #[test]
    fn finetune_summary_separates_base_lora_and_total() {
        let report = cortex_ai::FinetuneReport {
            steps: 1,
            tokens: 8,
            train_tokens: 8,
            validation_tokens: 0,
            parameters: 29472,
            base_parameters: 26400,
            trainable_parameters: 3072,
            lora_parameters: 3072,
            quantized_bits: None,
            final_loss: 1.5,
            best_train_loss: 1.5,
            validation_loss: None,
            validation_perplexity: None,
            resumed: false,
            elapsed_ms: 1,
        };
        let summary = format_finetune_summary(&report, Path::new("out"));
        assert!(summary.contains("base parameters 26400; LoRA 3072; total 29472"));
    }
}
