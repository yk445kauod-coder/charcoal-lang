# Cortex

<p align="center">
  <img src="ide/public/logo-wordmark.svg#gh-light-mode-only" alt="Cortex" width="360">
  <img src="ide/public/logo-wordmark-dark.svg#gh-dark-mode-only" alt="Cortex" width="360">
</p>

<p align="center">
  <strong>A complete programming language with native tools: a Rust bytecode VM with a verifier, a tracing GC, a desktop IDE, LSP/DAP and a browser playground.</strong>
</p>

<p align="center">
  <a href="https://github.com/yk445kauod-coder/cortex/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/yk445kauod-coder/cortex/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/yk445kauod-coder/cortex/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/yk445kauod-coder/cortex?display_name=tag&sort=semver"></a>
  <a href="LICENSE"><img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg"></a>
  <a href="https://yk445kauod-coder.github.io/cortex/playground/"><img alt="Browser playground" src="https://img.shields.io/badge/playground-live-f0a24a"></a>
</p>

<p align="center">
  <a href="https://yk445kauod-coder.github.io/cortex/playground/"><strong>▶ Try Cortex in your browser</strong></a>
  &nbsp;·&nbsp;
  <a href="#install">Install</a>
  &nbsp;·&nbsp;
  <a href="docs/GETTING_STARTED.md">Docs</a>
  &nbsp;·&nbsp;
  <a href="examples/">Examples</a>
  &nbsp;·&nbsp;
  <a href="https://github.com/yk445kauod-coder/cortex/releases/latest">Releases</a>
</p>

<p align="center">
  <a href="https://github.com/yk445kauod-coder/cortex/releases/download/demo-v2/cortex-demo-v2-1080p.mp4">
    <img src="https://github.com/yk445kauod-coder/cortex/releases/download/demo-v2/cortex-demo-v2-poster.png" alt="Cortex walkthrough" width="820">
  </a>
  <br>
  <sub>72-second walkthrough, eight scenes (1080p h264, 11 MB, with sound) &middot;
  <a href="https://yk445kauod-coder.github.io/cortex/playground/">or run it in the playground</a></sub>
</p>

<p align="center">
  <img src="docs/assets/playground-hero.png" alt="The Cortex playground: file tabs, a highlighted editor, the outline panel and program output" width="920">
</p>

<p align="center">
  <a href="https://yk445kauod-coder.github.io/cortex/assets/demo-720p.mp4"><img src="docs/assets/poster.png" alt="Watch the 22 second tour" width="920"></a>
  <br>
  <sub>22 s tour, rendered from the brand assets | <a href="https://yk445kauod-coder.github.io/cortex/assets/demo.mp4">1080p</a></sub>
</p>

## What is Cortex?

Cortex is an open-source, general-purpose programming language built for three kinds of
work: production systems, machine learning and data analysis. One toolchain runs on the desktop, the server and the browser.
It has:

- **A real toolchain, not a toy interpreter.** A UTF-8 lexer, parser, resolver,
  bytecode compiler, verifier and stack VM, written in Rust.
- **Bilingual diagnostics.** Every error carries an English and Arabic message,
  a stable code (`CTX…`), and a source frame with line and column.
- **One language, several targets.** Native executables, portable `.cortexc`
  bytecode, WebAssembly, static web pages and Android APK scaffolding.
- **Batteries included.** Classes and inheritance, async/await, pattern
  matching, a tracing GC, a package manager, a formatter, a linter and a
  debugger.
- **Machine learning in the language itself.** A native dense tensor type with
  `f32`/`f64`/`bf16`/`i64` values (all stored as `f64`), reverse-mode autograd,
  layers (Linear, Conv2d, LayerNorm, Embedding, single-head attention,
  Sequential), SGD/momentum/AdamW with resumable optimizer state and training
  helpers. There is no Python bridge or C ABI yet.
- **Data analysis without a second tool.** `csv_parse`, `csv_stringify`,
  `group_by`, `sort_by` and `json_parse` ship in the standard library, with
  `matrix_*` and `stats_*` packages for means, medians, variance, correlation,
  moving averages and outliers. Each package states its own limits at the top of
  the file (`status: beta`, unbenchmarked).
- **A short path from zero to running code.** No account, no server and no
  runtime dependency for the browser playground.

Cortex is not a Python or JavaScript drop-in. It is a complete language with
its own grammar, bytecode format and standard library.

## At a glance

| Area | What ships today |
| --- | --- |
| Language | Classes, single inheritance, closures, `try`/`catch`, `match`, `async`/`await`, multiline strings, trailing-operator continuation, natural-language aliases (`set x to 1`, `repeat 3 times`, `for each`) |
| Runtime | Rust bytecode VM, tracing GC, 64 MiB heap cap, stack-overflow guard, deterministic bytecode verifier |
| Machine learning | Native tensors (`f64` storage; `f32`/`f64`/`bf16`/`i64` values), reverse-mode autograd, Linear / Conv2d / LayerNorm / Embedding / single-head attention / Sequential, SGD, momentum, AdamW with resumable state, gradient clipping, dropout, pooling, one-hot, tensor-level causal/masked scaled dot-product attention |
| Data analysis | `csv_parse`, `csv_stringify`, `group_by`, `sort_by`, `json_parse`, `matrix_*` and `stats_*` packages (beta) |
| Standard library | Tensors, autograd and `nn` layers, math and vectors (`tanh`, `erf`, `round`, `matmul_f64`), collections (`map`, `filter`, `reduce`, `sort_desc`), crypto (`sha256`, `hmac_sha256`, `uuid`), atomic file writes, HTTP servers and terminal helpers |
| Diagnostics | English + Arabic messages, stable `CTX` codes, source frames, runtime stack traces, `CTX314` capacity limits |
| Tools | `cortex` CLI, TUI/REPL, `cortex-ide`, LSP, DAP, formatter, linter, package manager, plugin hooks |
| Targets | Linux, macOS and Windows binaries; `.cortexc`; WASM; static web; Android APK scaffold |
| Editors | Desktop IDE (Monaco), VS Code extension, LSP and DAP |
| Tests | 650+ workspace tests, 86 conformance cases, parser and VM fuzz targets |

## Try it

### Browser playground

The [playground](https://yk445kauod-coder.github.io/cortex/playground/) compiles and
runs Cortex entirely in the page with WebAssembly: the compiler, the bytecode VM and
the standard library are one `.wasm` file, and nothing you type is uploaded.

It is built like a small editor rather than a text box:

| | |
|---|---|
| **Editor** | Token highlighting from a Cortex lexer, line numbers, auto-indent, bracket pairs, comment toggle, duplicate or move a line, find with match counts, go to line, font size |
| **Files** | Several buffers in tabs, import and export `.cortex`, workspace restored from local storage |
| **Panels** | Output, Problems (compiler diagnostics, click to jump to the line, Arabic message beside the English), Canvas, Tokens, Outline, run statistics |
| **Examples** | Thirteen programs from `Hello, world` to pattern matching, try/catch, natural-language syntax and a sine curve drawn pixel by pixel |
| **Chrome** | Command palette (`Ctrl` + `K`), shortcut sheet (`?`), share links that carry the source in the fragment, light and dark themes, resizable split, phone layout |

<p align="center">
  <img src="docs/assets/playground-hello.png" alt="Hello World running in the playground, with English and Arabic output" width="880">
</p>
<p align="center">
  <img src="docs/assets/playground-problems.png" alt="A syntax error reported in the Problems panel, with the offending line marked" width="430">
  <img src="docs/assets/playground-chart.png" alt="The canvas chart example drawing bars from pixels computed by the VM" width="430">
</p>
<p align="center">
  <img src="docs/assets/playground-arabic.png" alt="Arabic source running with Arabic output in the playground" width="430">
  <img src="docs/assets/playground-tokens.png" alt="The token stream panel showing keywords, strings and punctuation" width="430">
</p>
<p align="center">
  <img src="docs/assets/playground-mobile.png" alt="The playground on a phone: editor above, output below, examples in a drawer" width="230">
</p>

### Install

Linux and macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/yk445kauod-coder/cortex/main/scripts/install.sh \
  | bash -s -- --add-to-path
```

Windows PowerShell:

```powershell
Invoke-WebRequest https://raw.githubusercontent.com/yk445kauod-coder/cortex/main/scripts/install.ps1 -OutFile install.ps1
powershell -ExecutionPolicy Bypass -File .\install.ps1 -AddToPath
```

The installers verify the archive SHA-256 **and** its Ed25519 signature against
the pinned public key in `scripts/cortex-signing.pub`. Pass
`--version 4.2.6` (or `-Version 4.2.6`) to pin a release. Prebuilt archives are
on the [releases page](https://github.com/yk445kauod-coder/cortex/releases/latest).

### Build from source

```bash
git clone https://github.com/yk445kauod-coder/cortex
cd cortex
cargo build --release -p cortex-cli --bin cortex
./target/release/cortex --version
```

The IDE adds a Vite frontend:

```bash
npm --prefix ide install
npm --prefix ide run build
cargo build --release -p cortex-ide
```

## Hello, Cortex

```cortex
class Greeter:
  func init name:
    me.name = name
  func greet:
    show "Hello, " + me.name + "!"

g = Greeter("Nour")
g.greet()
```

```text
Hello, Nour!
```

Run it:

```bash
cortex new hello
cd hello
cortex run
```

A new project contains `cortex.toml`:

```toml
name = "hello"
version = "0.1.0"
entry = "main.cortex"
```

`cortex run`, `check` and `build` work from the project directory or from
nested directories, and accept a project directory as well as a file.

## Why Cortex?

- **Diagnostics in two languages.** Every error carries an Arabic message beside the
  English one, with the same CTX code, source frame and hint.
- **Errors that teach.** Instead of `unexpected token`, Cortex says what it
  expected, where, in both languages, with a hint.
- **One binary, many jobs.** `cortex run`, `check`, `test`, `repl`, `build`,
  `pkg`, `framework`, `plugin`, `lsp`, `dap` and `debug` live in one CLI.
- **Small surface, real semantics.** The language is deliberately compact, but
  it has a verifier, a GC, a stack-overflow guard and a conformance suite rather than
  hand-waved behavior.
- **Open and auditable.** MIT / Apache-2.0, reproducible packaging scripts,
  signed artifacts and a public security policy.

## Performance

Measured on Linux x86_64 with the release build. These are budgets, not
cross-language benchmark claims.

| Workload | Result |
| --- | --- |
| CLI startup (`cortex --version`) | ~18 ms |
| 100k `for` range loop | ~47 ms |
| 100k `for each` loop | ~47 ms |
| 1M `for` range loop | ~345 ms |
| 100k `push` | ~47 ms |
| Release binary | ~20 MB |

Run `scripts/bench-for.sh`, `scripts/bench-push.sh` and `scripts/bench-index.sh`
to reproduce the numbers. The remaining hot spots are tracked in
`docs/PRODUCTION_READINESS.md`.

## Architecture

```mermaid
flowchart LR
  A[.cortex source] --> B[Lexer]
  B --> C[Parser]
  C --> D[Resolver]
  D --> E[Bytecode compiler]
  E --> F[Verifier]
  F --> G[Bytecode VM]
  G --> H[Tracing GC]
  G --> I[Native functions]
  J[IDE] --> K[Rust API]
  L[LSP] --> C
  M[DAP] --> G
  N[WASM / web] --> G
```

- `crates/cortex-syntax` — lexer, parser, diagnostics
- `crates/cortex-bytecode` — instruction set, serialization, versioning
- `crates/cortex-vm` — stack VM, GC, heap, sandbox, debug hook
- `crates/cortex-std` — native functions and standard library
- `crates/cortex-runtime` — execution, async, values
- `crates/cortex-cli` — CLI, TUI, REPL, bundle, build targets
- `crates/cortex-ide` — Rust API server for the desktop IDE
- `crates/cortex-lsp` / `cortex-dap` — language and debug servers
- `crates/cortex-web` / `cortex-wasm` — web target and WASM bridge
- `crates/cortex-ai` — CPU tensors, autograd, transformer, BPE and training
- `ide/` — Vite + Monaco desktop IDE
- `editors/vscode` — VS Code extension

## Examples

| Example | What it shows |
| --- | --- |
| [`examples/hello.cortex`](examples/hello.cortex) | The smallest program |
| [`examples/natural.cortex`](examples/natural.cortex) | Natural-language syntax, loops, regex |
| [`examples/site/main.cortex`](examples/site/main.cortex) | A real site with routing, forms and localStorage |
| [`examples/ml_linear.cortex`](examples/ml_linear.cortex) | Linear regression from scratch |
| [`examples/chart.cortex`](examples/chart.cortex) | Canvas charts |
| [`docs/playground/examples/`](docs/playground/examples/) | Browser-ready examples |

## IDE, LSP and debugger

The desktop IDE (`cortex-ide`) includes a Monaco editor, file tree,
run/check, a problems panel, package management, build targets and an AI
assistant. Start it with:

```bash
cortex-ide
```

The language server provides diagnostics, completion, definition, hover,
references, rename, formatting, semantic tokens and quick fixes. The debug
adapter supports breakpoints, conditional breakpoints, logpoints, stepping,
scopes, variables, `setVariable`, `evaluate` and `pause`.

- VS Code extension: [`editors/vscode`](editors/vscode)
- LSP setup and capabilities: [`docs/LSP.md`](docs/LSP.md)
- Debugging guide: [`docs/DEBUGGER.md`](docs/DEBUGGER.md)
- TUI and REPL: [`preview/index.html`](preview/index.html)

The Code-OSS branding kit in `editors/vscode-oss` is legacy; a from-scratch
RSCode editor is **not implemented**.

## Tensors, autograd and neural networks

Cortex has a native dense tensor type with `f64`/`f32`/`bf16`/`i64` values
(every tensor is stored as `f64` today), shape checks, broadcasting, matrix
multiplication, slicing, convolution and reverse-mode autograd. Differentiable leaves are created with
`tensor(value, shape, dtype, true)`; `tensor_grad(loss, leaf)` returns the
gradient of any composed expression.

```cortex
set x to tensor([[0, 0], [0, 1], [1, 0], [1, 1]])
set y to tensor([[0], [1], [1], [0]])
set model to nn_sequential([nn_linear(2, 8, true, 1), nn_relu(), nn_linear(8, 1, true, 2)])
set loss to tensor_sum((nn_forward(model, x) - y) * (nn_forward(model, x) - y))
set grads to []
for p in nn_parameters(model) {
  push(grads, tensor_grad(loss, p))
}
nn_apply_grad(model, grads, 0.1)
```

Layers include Linear, Conv2d, ReLU, LayerNorm, Embedding, single-head
attention and Sequential. Functional helpers add sigmoid, tanh, GELU, SiLU,
max/average pooling, dropout, masked fill, one-hot encoding and scaled
dot-product attention. Training helpers cover no-grad scopes, warmup,
cosine/step schedules, loss scaling and gradient clipping, and
`nn_apply_grad` can clip the global gradient norm in the same step.
`nn_optimizer("adamw", ...)` keeps step counters and moment buffers that
`nn_optimizer_state_dict` / `nn_optimizer_load_state_dict` round-trip, so a
training loop can resume exactly. See
[`docs/STANDARD_LIBRARY.md`](docs/STANDARD_LIBRARY.md).

## AI runtime

`cortex-ai` is a real CPU training and inference stack: byte-level BPE,
safetensors checkpoints, a decoder-only transformer with causal multi-head
attention, cross-entropy training, temperature/top-k/top-p sampling,
contrastive bi-encoder embeddings and hybrid RAG. It can run local
Hugging Face BERT, XLM-RoBERTa, DistilBERT and Llama/Mistral checkpoints. It
never downloads models implicitly; `cortex ai hf` is the explicit Hugging Face
datasets/model client.

```bash
# Train a small model on a UTF-8 corpus.
cortex ai train corpus.txt --out model --steps 200 --seq-len 64

# Evaluate, resume, inspect, tokenize and generate.
cortex ai eval --model model corpus.txt --json
cortex ai normalize "أَهْــلاً ١٢٣"
cortex ai train corpus.txt --out model --resume --steps 50 --warmup 5
CORTEX_AI_API_KEY=change-me cortex ai serve --model model --bind 127.0.0.1:8080
cortex ai serve --model model --embedding-model embedding --rag-index corpus.rag
cortex ai inspect --model model --json
cortex ai tokenize --model model "مرحبا"
cortex ai generate --model model --max-new 64 "Cortex"

# Fine-tune, adapt, quantize and chat.
cortex ai finetune chat.jsonl --model model --out tuned --format chat --steps 200
cortex ai finetune chat.jsonl --model model --out tuned-q4 --format chat --qlora-bits 4
cortex ai quantize --model tuned --out tuned-q8 --bits 8
cortex ai chat --model tuned
cortex ai self-improve docs/ --model tuned --out improved --steps 20

# Embeddings and RAG.
cortex ai train-embedding pairs.tsv --out embedding --steps 200
cortex ai rag index docs/ --embedding-model embedding --out corpus.rag
cortex ai rag add more-docs/ --index corpus.rag --embedding-model embedding
cortex ai rag query --index corpus.rag --embedding-model embedding \
  --generator-model model "ما هي عاصمة مصر؟"

# Explicit Hugging Face datasets, open embedding and causal models.
cortex ai hf dataset Salesforce/wikitext --config wikitext-2-raw-v1 \
  --split train --limit 1000 --out corpus.jsonl
cortex ai hf model sentence-transformers/all-MiniLM-L6-v2 --out minilm
cortex ai rag index docs/ --embedding-model minilm --out minilm.rag
cortex ai hf model hf-internal-testing/tiny-random-LlamaForCausalLM --out tiny-llama
cortex ai generate --model tiny-llama --max-new 16 "Cairo"
```

The default runtime is CPU-only. CUDA and Metal model execution are available
with the `cuda` and `metal` features; portable CUDA, Metal,
ROCm and WebGPU kernels are available through `cortex ai gpu`. ONNX import and
Hugging Face LoRA/QLoRA are not implemented; full fine-tuning of single-file
Hugging Face Llama/Mistral checkpoints is. See
[`docs/GPU.md`](docs/GPU.md). Do not treat this as a hosted-LLM product. The HTTP server exposes `/`, `/v1/chat/completions`,
`/v1/embeddings` and `/v1/rag`; the first is a built-in chat page and the
last two need `--embedding-model` and `--rag-index`. See
[`docs/AI.md`](docs/AI.md).

## Arabic

<div dir="rtl" align="right">

### عربي

Cortex لغة برمجة عربية أولاً، مكتوبة بلغة Rust، مع آلة افتراضية للبايت كود
وجامع قمامة (GC) ومحرر IDE وخادم لغة LSP ومصحح أخطاء DAP.

- رسائل الأخطاء بالعربية والإنجليزية مع رقم خط وعمود.
- أسماء المتغيرات والدوال والنصوص بالعربية مدعومة بالكامل.
- أمثلة جاهزة للتشغيل في المتصفح من دون تثبيت.
- ترخيص مزدوج MIT / Apache-2.0.

جرّب [الملعب في المتصفح](https://yk445kauod-coder.github.io/cortex/playground/)،
أو ابدأ من [`docs/GETTING_STARTED.md`](docs/GETTING_STARTED.md).

</div>

## Status and limitations

Cortex **4.2.6** is the current release. It adds list and string slicing,
`lambda` closures, `f"..."` interpolation, membership operators, collection
transforms, math/crypto/file helpers and the `CTX314` capacity diagnostic.
See [`CHANGELOG.md`](CHANGELOG.md).

The workspace passes `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace` (650+ tests), `scripts/m1a-acceptance.sh`,
`scripts/bench-for.sh` and the web-fetch e2e suite. Parser and VM fuzz targets
have each completed 1,000,000 runs without a crash.

Known limitations, stated plainly:

- The AI runtime defaults to CPU. CUDA/Metal model execution is feature-gated;
  portable CUDA/Metal/ROCm/WebGPU kernels are in `cortex-gpu`. There is no ONNX
  import, fused quantized kernel, or ROCm/WebGPU autograd path yet. The
  pure-Cortex ML packages remain small utilities.
- Dictionaries use a lazy hash index for hashable keys; list/dict keys still
  fall back to a linear structural scan.
- Coverage is ~67% line, below the 80% target.
- Native macOS arm64 is cross-built and architecture-checked, but not executed
  in CI.
- Package signatures use a project manifest key ring by default; `cortex pkg
  trust --global` (or `CORTEX_TRUSTED_KEYS`) installs an independent user-level
  trust root that takes precedence for registry installs.
- File sandboxing is opt-in (`--sandbox` or `CORTEX_SANDBOX_ROOT`); plain
  `cortex run` keeps host filesystem access.
- RSCode is not implemented.

See [`docs/PRODUCTION_READINESS.md`](docs/PRODUCTION_READINESS.md) for the
measured gates and the remaining work.

## Documentation

- [`docs/GETTING_STARTED.md`](docs/GETTING_STARTED.md) — install, first project, editor setup
- [`docs/LANGUAGE_REFERENCE.md`](docs/LANGUAGE_REFERENCE.md) — syntax, types and stdlib
- [`docs/LANGUAGE_SPECIFICATION.md`](docs/LANGUAGE_SPECIFICATION.md) — normative behavior
- [`docs/RUNTIME_ARCHITECTURE.md`](docs/RUNTIME_ARCHITECTURE.md) — compiler, VM, GC and toolchain
- [`docs/WEB.md`](docs/WEB.md) — web target, `web_fetch`, CSP and CORS
- [`docs/PACKAGE_REGISTRY.md`](docs/PACKAGE_REGISTRY.md) — packages and signing
- [`docs/RELEASING.md`](docs/RELEASING.md) — release and signing flow
- [`SECURITY.md`](SECURITY.md) — security policy and reporting

## Contributing

Contributions are welcome. Fork the repository, create a topic branch, add
tests for behavior changes, and open a pull request. Run the same gates as CI:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Please keep Apache-2.0/MIT notices for RSCode- and VS Code-derived code, and do
not use Microsoft branding, icons, marketplace listings or telemetry.

## License

Cortex is dual-licensed under the [MIT License](LICENSE) and the
[Apache License 2.0](LICENSE-APACHE). You may use it under either license.

## Modules and packages

A module is a normal `.cortex` file. Put imports at the top of the file:

```text
use mathx

show sum([1, 2, 3, 4])
show average([2, 4, 6])
```

The loader searches, in order: the importing file's directory, `packages/<name>.cortex`,
`packages/<name>/main.cortex`, `src/<name>.cortex`, and the project root. Dotted names map to
directories: `use robot.kinematics` loads `packages/robot/kinematics.cortex`.

Cortex IDE's package panel writes the module into `packages/<name>.cortex` and records
the version in `cortex.toml`:

```toml
[dependencies]
mathx = "0.1.0"
```

Diagnostics from an imported module keep that module's file name and line number, so the
problems panel can jump to `packages/mathx.cortex:12` directly.

## Package manager

Cortex ships with a bundled catalog of **100 packages** and **1204 documented functions**.
Packages are normal `.cortex` modules, so installing one is just copying its source into
`packages/` and recording it in `cortex.toml`.

```bash
cortex pkg list
cortex pkg search text
cortex pkg info text_basic
cortex pkg install text_basic
cortex pkg remove text_basic
cortex pkg update
cortex pkg verify

# Install a package from a remote registry (BLAKE3-verified)
cortex pkg install my_pkg --registry https://example.com/index.json --version 1.0.0
```

`cortex pkg install` writes `packages/<name>.cortex`, adds a `[dependencies]` entry, and
regenerates `cortex.lock` with a version and BLAKE3 checksum for every dependency.
`cortex pkg verify` re-hashes installed package files and fails on tampering or a
stale lockfile.
The catalog covers text, lists, math, statistics, algorithms, data, validation, encoding,
time, web, AI, agents, automation, security, design, documents, databases, quantum and
scientific computing, visualization, testing and system helpers. Remote registries are also supported: an `index.json` points at package
archives, and every download is size-limited and checked against its BLAKE3 checksum.

## Frameworks

Frameworks are project templates with a manifest contract and preinstalled dependencies.

```bash
cortex framework list
cortex framework info web
cortex new my-app --template web
```

Built-in templates (starting points, not full frameworks):

| Name | Purpose |
| --- | --- |
| `blank` | Minimal Cortex program |
| `cli` | Command-line application |
| `web` | Web pages: HTML, CSS and DOM events |
| `ai` | Vectors and model metrics |
| `robotics` | Kinematics and PID control |
| `game` | Grids and scoring |

A scaffolded project records the template in `cortex.toml`:

```toml
[framework]
name = "web"
version = "0.1.0"
entry = "main.cortex"
```

## Plugins

Plugins are small Cortex modules with lifecycle hooks. A project declares them in
`cortex.toml` and keeps their source under `plugins/`.

```bash
cortex plugin list
cortex plugin add trace
cortex plugin run on_start
cortex plugin run on_run
cortex plugin remove trace
```

A plugin module exports functions named `<plugin>_<hook>`:

```text
func trace_on_start {
  show "[trace] tracing enabled"
}

func trace_on_run {
  show "[trace] run"
}
```

Built-in plugins are `format`, `lint` and `trace`. Hooks are `on_start`, `on_run` and
`on_build`; a plugin only runs hooks it declares. New projects start with `format` and
`lint` enabled.

## Cortex IDE

Cortex IDE is a native application: the React + Monaco UI is embedded in the
`cortex-ide` binary, so users do not need Node, Vite or a separate web server.

```bash
# Development: rebuild the UI, then launch the native app
npm --prefix ide run build
cargo build -p cortex-ide -p cortex-cli
./target/debug/cortex ide --project examples/ide-project

# Or launch the IDE binary directly
./target/debug/cortex-ide examples/ide-project
```

The app opens `http://127.0.0.1:12001` and keeps the project on disk. Use
`--port` to change the port and `--no-open` for headless environments.

Build a redistributable IDE package:

```bash
./scripts/package-ide.sh
# dist/cortex-4.2.6.tar.gz
```

The archive contains `bin/cortex`, `bin/cortex-ide`, `bin/cortex-lsp`
and an example project. The frontend assets are compiled into the
binary, so the archive runs from any directory. The AI assistant uses an OpenAI-compatible endpoint when
`CORTEX_AI_API_KEY` (or `OPENAI_API_KEY`) is set, and falls back to a local explainer
when no key is configured.

The welcome screen shows the Braille **CORTEX** wordmark under the logo, and
the Info button opens an About panel with the same wordmark and version.

### VS Code

`editors/vscode` is a full extension: a language client for `cortex lsp`, the
`cortex dap` debugger, a `Cortex: Show Logo` webview, and run/check
commands. Package it with `npx @vscode/vsce package`; a prebuilt
`cortex-language-0.2.0.vsix` ships in that folder. `editors/vscode-oss`
contains an idempotent Code-OSS branding kit (`apply-branding.sh` + `build.sh`)
for a Cortex-branded distribution.

## Build targets in the IDE

The IDE builds complete applications for several platforms. Choose the hammer
icon, select a target and press **ابنِ**:

- **Windows EXE** and **Linux** — standalone native executables.
- **macOS app** — a `.app` bundle with `Info.plist`.
- **Web Dist** — HTML + WASM + bytecode for any static host.
- **WASM** — the Cortex runtime and bytecode for embedding.
- **WASM interface** — `cortex_alloc`, `cortex_run`, `cortex_output_ptr`,
  `cortex_output_len`, `cortex_canvas_ptr`, `cortex_canvas_len`,
  `cortex_canvas_width`, `cortex_canvas_height`, `cortex_push_input`
  (queue a line for `read_line()`) and `cortex_dealloc`.
- **Android / APK** — a WebView project; builds the APK when Android SDK and
  Gradle are installed, otherwise leaves a ready-to-build project.

See [Build targets](docs/BUILD_TARGETS.md) for outputs, host requirements and
verification commands.

## Build commands

```bash
# Standalone executable next to the source: hello/main.cortex -> hello/main
cortex build hello

# Choose the output path
cortex build hello/main.cortex -o dist/hello

# Portable bytecode (no launcher, no native code)
cortex build hello/main.cortex --emit bytecode -o dist/hello.cortexc
cortex run dist/hello.cortexc
```

`cortexc build --bytecode` remains available as a compatibility alias for
building a standalone executable.

## ASCII-LOGO example

`examples/ascii_logo` converts a PNG/JPG to ASCII, Unicode blocks or Braille in
pure Cortex (the shell launcher only forwards arguments):

```bash
./examples/ascii_logo/ascii-logo examples/ascii_logo/logo.png --braille --width 40
./examples/ascii_logo/ascii-logo examples/ascii_logo/logo.jpg --width 60 --out logo.txt
./scripts/package-ascii-logo.sh   # deterministic archives + SHA-256
```

## Tests

`cortex test` runs every `.cortex` file under the project's `tests/` directory:

```bash
cortex test hello
```

Use `assert(condition)` and `assert_eq(left, right)` in test files. A failed
assertion is `CTX306`; the runner prints the source frame, then a summary such
as `2 passed; 1 failed`, and exits `1` if anything failed.

## Catching errors

Runtime errors and explicit `throw` values can be caught. A caught runtime error
arrives as a readable string such as `CTX301: division by zero`.

```text
try {
  show 1 / 0
} catch err {
  show "caught: " + err
}

try {
  throw "something went wrong"
} catch {
  show "recovered"
}
```

`raise` is an alias for `throw`. A `return`, `break` or `continue` inside a
`try` block cleans up its handler correctly.

## Example

```text
show "Hello, Cortex!"

func add a b:
  return a + b

show add 2 3
```

Classes and methods use `me` for the current instance:

```text
class Person:
  func init name:
    me.name = name

  func greet:
    show "Hi " + me.name

p = Person("Ali")
p.greet()
```

Classes support single inheritance with `inherit`; a subclass method overrides the
base method of the same name.

Async functions return a future. Cortex 1.2 uses a cooperative scheduler:
the body runs as a scheduled task, `await` suspends until the future is ready,
`pending()` never completes by itself, and `cancel(future)` stops a task and
the future it is waiting on. Errors escaping a task are stored in its future
and re-raised at `await`; a rejected future that is never awaited raises
`CTX307` when the program ends.

```cortex
async func add a b:
  return a + b

show await add(2, 3)   # 5

async func slow:
  return await pending()

f = slow()
show cancel(f)         # true
try {
  await f
} catch e {
  show "cancelled"     # CTX308
}
```

Blocks can use indentation or braces, and the two styles can be mixed:

```text
func greet name {
  show "Hello, " + name
}

if true {
  greet("Ali")
} else {
  show "not ok"
}
```

### Natural-language style

Cortex accepts a more natural spelling for the parts beginners usually find
hard. Colons are optional when a block is indented, and braces can replace
indentation entirely.

```text
set count to 0
repeat 3 times {
  set count to count + 1
}

for each item in [10, 20, 30] {
  show item
}

for i from 1 to 3 {
  show i
}

function double x {
  return x * 2
}

if double(2) equals 4 then {
  show "four"
} otherwise {
  show "not four"
}

if count is greater than 2 and count is at most 3 {
  show "done"
} else if count is 2 {
  show "two"
} else {
  show "other"
}

loop {
  set count to count - 1
  if count is 0 {
    break
  }
}
```

`fn` is short for `func`, `ret` is short for `return`, and `&&`, `||`, `!`
work like `and`, `or`, `not`. A semicolon can separate statements on one line:

```text
a = 1; b = 2; show a + b
```

Regular expressions are plain function calls, so no extra punctuation is
needed:

```text
text = "order 123 shipped"
if matches(text, "[0-9]+") {
  show find(text, "[0-9]+")      # 123
  show replace(text, "[0-9]+", "#")
}
```

`matches(text, pattern)` returns a boolean, `find(text, pattern)` returns the
first match or `null`, and `replace(text, pattern, replacement)` replaces every
match.

Cortex is beginner-first and agent-first: `for each` removes manual index
setup, blocks do not need punctuation, and `cortex check --json` returns
machine-readable diagnostics for tools and agents.

Source files use the `.cortex` extension.

## Diagnostics

| Code | Meaning |
| --- | --- |
| `CTX001` | Lexer error: invalid token, indentation, or unterminated string |
| `CTX002` | Parser error: expected token or malformed statement |
| `CTX003` | Unknown name |
| `CTX201`–`CTX204` | Resolver / compiler errors |
| `CTX301` | Arithmetic error, overflow, or division by zero |
| `CTX302` | Type mismatch or wrong arity |
| `CTX303` | Debugger stop |
| `CTX304` | Index or key out of range |
| `CTX305` | Invalid regular expression |
| `CTX306` | Assertion failed |
| `CTX307` | Uncaught `throw` / `raise` value |
| `CTX308` | Cancelled future |
| `CTX309` | Async deadlock |
| `CTX310` | Heap byte limit exceeded |
| `CTX311` | Host I/O failure |
| `CTX312` | Stack overflow: call depth exceeded |
| `CTX313` | Wall-clock timeout |
| `CTX314` | Collection, text or live-object capacity limit exceeded |
| `CTX399` | Internal native error |

Every diagnostic includes English and Arabic text. The CLI prints a Rust-style
code frame with the source line and caret:

```text
error[CTX301]: division by zero
  --> app.cortex:2:1
   |
  2 | show 1 / 0
   | ^
  = Arabic: قسمة على صفر
  = stack: main
```

Compile-time errors point at the exact token. Runtime errors point at the
statement line and include the call stack. Exit codes are `0` for success, `1`
for user errors, and `2` when the tool itself cannot continue.

## Workspace

| Crate | Role |
| --- | --- |
| `cortex-syntax` | Source maps, tokens, lexer, AST, parser, diagnostics |
| `cortex-pkg` | `cortex.toml` manifest parsing and project discovery |
| `cortex-semantic` | Name resolution |
| `cortex-bytecode` | Bytecode model, compiler, verifier and serialization |
| `cortex-vm` | Heap, GC, call frames and bytecode execution |
| `cortex-std` | Native standard-library functions |
| `cortex-runtime` | Host facade (`compile_source`, `run_source`, `run_module`) |
| `cortex-cli` | `cortex` and `cortexc` binaries |
| `cortex-conformance` | Conformance-case loader and runner |

## More documentation

- [Installation](docs/INSTALLATION.md)
- [Getting started](docs/GETTING_STARTED.md)
- [Language reference](docs/LANGUAGE_REFERENCE.md) and
  [language specification](docs/LANGUAGE_SPECIFICATION.md)
- [Standard library](docs/STANDARD_LIBRARY.md)
- [CLI reference](docs/CLI_REFERENCE.md)
- [Modules and packages](docs/MODULES_AND_PACKAGES.md)
- [Runtime architecture](docs/RUNTIME_ARCHITECTURE.md)
- [Bytecode format](docs/BYTECODE_FORMAT.md)
- [Security](docs/SECURITY.md)
- [Contributing](docs/CONTRIBUTING.md)
- [Editor support](editors/README.md) for VS Code, Neovim/Vim and Sublime Text
- [Language server](docs/LSP.md)
- [Debugger](docs/DEBUGGER.md) and [DAP adapter](docs/DAP.md)
- [Brand and logo prompt](docs/BRAND.md)
- [Build targets](docs/BUILD_TARGETS.md)
- [IDE packaging](docs/IDE_PACKAGING.md)
- [Releasing](docs/RELEASING.md)
- [Versioning](docs/VERSIONING.md)
- [Package registry protocol](docs/PACKAGE_REGISTRY.md)
- [Formatter and linter](docs/FORMATTER.md)

## Verification

```bash
bash scripts/m1a-acceptance.sh
```

This runs formatting checks, clippy, all workspace tests, the conformance suite and the hello-world example.

## Benchmarks

```bash
python3 scripts/bench.py            # compare with benchmarks/baseline.json
python3 scripts/bench.py --check    # exit 1 on a >1.5x regression
python3 scripts/bench.py --update   # rewrite the baseline
```

The suite covers arithmetic loops, recursion, string building, list pushes,
dictionary writes and class allocation. It builds the release CLI and reports
the median of five runs per case.
