# CharCoal

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="ide/public/logo-wordmark-dark.svg">
    <img src="ide/public/logo-wordmark.svg" alt="CharCoal" width="360">
  </picture>
</p>

<p align="center">
  <strong>An Arabic-first programming language with a Rust VM, a tracing GC, a desktop IDE, LSP/DAP and a browser playground.</strong>
</p>

<p align="center">
  <a href="https://github.com/yk445kauod-coder/charcoal-lang/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/yk445kauod-coder/charcoal-lang/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/yk445kauod-coder/charcoal-lang/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/yk445kauod-coder/charcoal-lang?display_name=tag&sort=semver"></a>
  <a href="LICENSE"><img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg"></a>
  <a href="https://yk445kauod-coder.github.io/charcoal-lang/playground/"><img alt="Browser playground" src="https://img.shields.io/badge/playground-live-f0a24a"></a>
</p>

<p align="center">
  <a href="https://yk445kauod-coder.github.io/charcoal-lang/playground/"><strong>▶ Try CharCoal in your browser</strong></a>
  &nbsp;·&nbsp;
  <a href="#install">Install</a>
  &nbsp;·&nbsp;
  <a href="docs/GETTING_STARTED.md">Docs</a>
  &nbsp;·&nbsp;
  <a href="examples/">Examples</a>
  &nbsp;·&nbsp;
  <a href="https://github.com/yk445kauod-coder/charcoal-lang/releases/latest">Releases</a>
</p>

<p align="center">
  <img src="docs/assets/charcoal-tour.gif" alt="CharCoal playground, IDE, REPL and canvas examples" width="900">
</p>

## What is CharCoal?

CharCoal is a small, readable language designed so that Arabic speakers can
learn and build in a language that speaks their language. It has:

- **A real toolchain, not a toy interpreter.** A UTF-8 lexer, parser, resolver,
  bytecode compiler, verifier and stack VM, written in Rust.
- **Bilingual diagnostics.** Every error carries an English and Arabic message,
  a stable code (`CHC…`), and a source frame with line and column.
- **One language, several targets.** Native executables, portable `.coalc`
  bytecode, WebAssembly, static web pages and Android APK scaffolding.
- **Batteries included.** Classes and inheritance, async/await, pattern
  matching, a tracing GC, a package manager, a formatter, a linter and a
  debugger.
- **A short path from zero to running code.** No account, no server and no
  runtime dependency for the browser playground.

CharCoal is not a Python or JavaScript drop-in. It is a complete language with
its own grammar, bytecode format and standard library.

## At a glance

| Area | What ships today |
| --- | --- |
| Language | Classes, single inheritance, closures, `try`/`catch`, `match`, `async`/`await`, natural-language aliases (`set x to 1`, `repeat 3 times`, `for each`) |
| Runtime | Rust bytecode VM, tracing GC, 64 MiB heap cap, fuel budget, deterministic bytecode verifier |
| Diagnostics | English + Arabic messages, stable `CHC` codes, source frames, runtime stack traces |
| Tools | `charcoal` CLI, TUI/REPL, `charcoal-ide`, LSP, DAP, formatter, linter, package manager, plugin hooks |
| Targets | Linux, macOS and Windows binaries; `.coalc`; WASM; static web; Android APK scaffold |
| Editors | Desktop IDE (Monaco), VS Code extension, LSP and DAP |
| Tests | 378 workspace tests, 53 conformance cases, parser and VM fuzz targets |

## Try it

### Browser playground

The [playground](https://yk445kauod-coder.github.io/charcoal-lang/playground/) compiles and
runs CharCoal entirely in the page with WebAssembly. Edit the source, press
**Run** (or `Ctrl` + `Enter`), and see real output, errors, canvas graphics and
HTTP calls. Nothing is uploaded.

### Install

Linux and macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/yk445kauod-coder/charcoal-lang/main/scripts/install.sh \
  | bash -s -- --add-to-path
```

Windows PowerShell:

```powershell
Invoke-WebRequest https://raw.githubusercontent.com/yk445kauod-coder/charcoal-lang/main/scripts/install.ps1 -OutFile install.ps1
powershell -ExecutionPolicy Bypass -File .\install.ps1 -AddToPath
```

The installers verify the archive SHA-256 **and** its Ed25519 signature against
the pinned public key in `scripts/charcoal-signing.pub`. Pass
`--version 3.2.4` (or `-Version 3.2.4`) to pin a release. Prebuilt archives are
on the [releases page](https://github.com/yk445kauod-coder/charcoal-lang/releases/latest).

### Build from source

```bash
git clone https://github.com/yk445kauod-coder/charcoal-lang
cd charcoal-lang
cargo build --release -p charcoal-cli --bin charcoal
./target/release/charcoal --version
```

The IDE adds a Vite frontend:

```bash
npm --prefix ide install
npm --prefix ide run build
cargo build --release -p charcoal-ide
```

## Hello, CharCoal

```coal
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
charcoal new hello
cd hello
charcoal run
```

A new project contains `charcoal.toml`:

```toml
name = "hello"
version = "0.1.0"
entry = "main.coal"
```

`charcoal run`, `check` and `build` work from the project directory or from
nested directories, and accept a project directory as well as a file.

## Why CharCoal?

- **Arabic-first, not Arabic-only.** Arabic identifiers, strings, diagnostics
  and right-to-left examples work naturally; English syntax is equally valid.
- **Errors that teach.** Instead of `unexpected token`, CharCoal says what it
  expected, where, in both languages, with a hint.
- **One binary, many jobs.** `charcoal run`, `check`, `test`, `repl`, `build`,
  `pkg`, `framework`, `plugin`, `lsp`, `dap` and `debug` live in one CLI.
- **Small surface, real semantics.** The language is deliberately compact, but
  it has a verifier, a GC, fuel limits and a conformance suite rather than
  hand-waved behavior.
- **Open and auditable.** MIT / Apache-2.0, reproducible packaging scripts,
  signed artifacts and a public security policy.

## Performance

Measured on Linux x86_64 with the release build. These are budgets, not
cross-language benchmark claims.

| Workload | Result |
| --- | --- |
| CLI startup (`charcoal --version`) | ~18 ms |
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
  A[.coal source] --> B[Lexer]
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

- `crates/charcoal-syntax` — lexer, parser, diagnostics
- `crates/charcoal-bytecode` — instruction set, serialization, versioning
- `crates/charcoal-vm` — stack VM, GC, heap, sandbox, debug hook
- `crates/charcoal-std` — native functions and standard library
- `crates/charcoal-runtime` — execution, async, values
- `crates/charcoal-cli` — CLI, TUI, REPL, bundle, build targets
- `crates/charcoal-ide` — Rust API server for the desktop IDE
- `crates/charcoal-lsp` / `charcoal-dap` — language and debug servers
- `crates/charcoal-web` / `charcoal-wasm` — web target and WASM bridge
- `ide/` — Vite + Monaco desktop IDE
- `editors/vscode` — VS Code extension

## Examples

| Example | What it shows |
| --- | --- |
| [`examples/hello.coal`](examples/hello.coal) | The smallest program |
| [`examples/natural.coal`](examples/natural.coal) | Natural-language syntax, loops, regex |
| [`examples/site/main.coal`](examples/site/main.coal) | A real site with routing, forms and localStorage |
| [`examples/ml_linear.coal`](examples/ml_linear.coal) | Linear regression from scratch |
| [`examples/chart.coal`](examples/chart.coal) | Canvas charts |
| [`docs/playground/examples/`](docs/playground/examples/) | Browser-ready examples |

## IDE, LSP and debugger

The desktop IDE (`charcoal-ide`) includes a Monaco editor, file tree,
run/check, a problems panel, package management, build targets and an AI
assistant. Start it with:

```bash
charcoal-ide
```

<p align="center">
  <img src="docs/assets/ide-welcome.png" alt="CharCoal IDE welcome screen" width="900">
</p>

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

## Arabic

<div dir="rtl" align="right">

### عربي

CharCoal لغة برمجة عربية أولاً، مكتوبة بلغة Rust، مع آلة افتراضية للبايت كود
وجامع قمامة (GC) ومحرر IDE وخادم لغة LSP ومصحح أخطاء DAP.

- رسائل الأخطاء بالعربية والإنجليزية مع رقم خط وعمود.
- أسماء المتغيرات والدوال والنصوص بالعربية مدعومة بالكامل.
- أمثلة جاهزة للتشغيل في المتصفح من دون تثبيت.
- ترخيص مزدوج MIT / Apache-2.0.

جرّب [الملعب في المتصفح](https://yk445kauod-coder.github.io/charcoal-lang/playground/)،
أو ابدأ من [`docs/GETTING_STARTED.md`](docs/GETTING_STARTED.md).

</div>

## Status and limitations

CharCoal **3.2.4** is the current patch release. It includes the parser-depth
fix, installer signature verification, web HTTP additions, the linear
`for`-loop fix, the browser playground and dual licensing. See
[`CHANGELOG.md`](CHANGELOG.md).

The workspace passes `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace` (378 tests), `scripts/m1a-acceptance.sh`,
`scripts/bench-for.sh` and the web-fetch e2e suite. Parser and VM fuzz targets
have each completed 1,000,000 runs without a crash.

Known limitations, stated plainly:

- No GPU tensors, autograd or deep-learning framework. The ML packages are
  small, pure-CharCoal utilities for vectors, linear models, k-NN, matrices and
  statistics.
- Dictionary indexing is still linear; a hash-table path is future work.
- Coverage is ~67% line, below the 80% target.
- Native macOS arm64 is cross-built and architecture-checked, but not executed
  in CI.
- Package signatures use the manifest key ring; there is no independently
  trusted registry key ring yet.
- File sandboxing is opt-in (`--sandbox` or `CHARCOAL_SANDBOX_ROOT`); plain
  `charcoal run` keeps host filesystem access.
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

CharCoal is dual-licensed under the [MIT License](LICENSE) and the
[Apache License 2.0](LICENSE-APACHE). You may use it under either license.

## Modules and packages

A module is a normal `.coal` file. Put imports at the top of the file:

```text
use mathx

show sum([1, 2, 3, 4])
show average([2, 4, 6])
```

The loader searches, in order: the importing file's directory, `packages/<name>.coal`,
`packages/<name>/main.coal`, `src/<name>.coal`, and the project root. Dotted names map to
directories: `use robot.kinematics` loads `packages/robot/kinematics.coal`.

CharCoal IDE's package panel writes the module into `packages/<name>.coal` and records
the version in `charcoal.toml`:

```toml
[dependencies]
mathx = "0.1.0"
```

Diagnostics from an imported module keep that module's file name and line number, so the
problems panel can jump to `packages/mathx.coal:12` directly.

## Package manager

CharCoal ships with a bundled catalog of **38 packages** and **364 documented functions**.
Packages are normal `.coal` modules, so installing one is just copying its source into
`packages/` and recording it in `charcoal.toml`.

```bash
charcoal pkg list
charcoal pkg search text
charcoal pkg info text_basic
charcoal pkg install text_basic
charcoal pkg remove text_basic
charcoal pkg update
charcoal pkg verify

# Install a package from a remote registry (BLAKE3-verified)
charcoal pkg install my_pkg --registry https://example.com/index.json --version 1.0.0
```

`charcoal pkg install` writes `packages/<name>.coal`, adds a `[dependencies]` entry, and
regenerates `charcoal.lock` with a version and BLAKE3 checksum for every dependency.
`charcoal pkg verify` re-hashes installed package files and fails on tampering or a
stale lockfile.
The catalog covers text, lists, math, statistics, algorithms, data, validation, encoding,
time, web, AI, robotics, games, finance, geometry, matrices, probability, IO, crypto and
system helpers. Remote registries are also supported: an `index.json` points at package
archives, and every download is size-limited and checked against its BLAKE3 checksum.

## Frameworks

Frameworks are project templates with a manifest contract and preinstalled dependencies.

```bash
charcoal framework list
charcoal framework info web
charcoal new my-app --template web
```

Built-in templates (starting points, not full frameworks):

| Name | Purpose |
| --- | --- |
| `blank` | Minimal CharCoal program |
| `cli` | Command-line application |
| `web` | Web pages: HTML, CSS and DOM events |
| `ai` | Vectors and model metrics |
| `robotics` | Kinematics and PID control |
| `game` | Grids and scoring |

A scaffolded project records the template in `charcoal.toml`:

```toml
[framework]
name = "web"
version = "0.1.0"
entry = "main.coal"
```

## Plugins

Plugins are small CharCoal modules with lifecycle hooks. A project declares them in
`charcoal.toml` and keeps their source under `plugins/`.

```bash
charcoal plugin list
charcoal plugin add trace
charcoal plugin run on_start
charcoal plugin run on_run
charcoal plugin remove trace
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

## CharCoal IDE

CharCoal IDE is a native application: the React + Monaco UI is embedded in the
`charcoal-ide` binary, so users do not need Node, Vite or a separate web server.

```bash
# Development: rebuild the UI, then launch the native app
npm --prefix ide run build
cargo build -p charcoal-ide -p charcoal-cli
./target/debug/charcoal ide --project examples/ide-project

# Or launch the IDE binary directly
./target/debug/charcoal-ide examples/ide-project
```

The app opens `http://127.0.0.1:12001` and keeps the project on disk. Use
`--port` to change the port and `--no-open` for headless environments.

Build a redistributable IDE package:

```bash
./scripts/package-ide.sh
# dist/charcoal-3.2.4.tar.gz
```

The archive contains `bin/charcoal`, `bin/charcoal-ide`, `bin/charcoal-lsp`
and an example project. The frontend assets are compiled into the
binary, so the archive runs from any directory. The AI assistant uses an OpenAI-compatible endpoint when
`CHARCOAL_AI_API_KEY` (or `OPENAI_API_KEY`) is set, and falls back to a local explainer
when no key is configured.

The welcome screen shows the Braille **CHARCOAL** wordmark under the logo, and
the Info button opens an About panel with the same wordmark and version.

### VS Code

`editors/vscode` is a full extension: a language client for `charcoal lsp`, the
`charcoal dap` debugger, a `CharCoal: Show Logo` webview, and run/check
commands. Package it with `npx @vscode/vsce package`; a prebuilt
`charcoal-language-0.2.0.vsix` ships in that folder. `editors/vscode-oss`
contains an idempotent Code-OSS branding kit (`apply-branding.sh` + `build.sh`)
for a CharCoal-branded distribution.

## Build targets in the IDE

The IDE builds complete applications for several platforms. Choose the hammer
icon, select a target and press **ابنِ**:

- **Windows EXE** and **Linux** — standalone native executables.
- **macOS app** — a `.app` bundle with `Info.plist`.
- **Web Dist** — HTML + WASM + bytecode for any static host.
- **WASM** — the CharCoal runtime and bytecode for embedding.
- **WASM interface** — `charcoal_alloc`, `charcoal_run`, `charcoal_output_ptr`,
  `charcoal_output_len`, `charcoal_canvas_ptr`, `charcoal_canvas_len`,
  `charcoal_canvas_width`, `charcoal_canvas_height`, `charcoal_push_input`
  (queue a line for `read_line()`) and `charcoal_dealloc`.
- **Android / APK** — a WebView project; builds the APK when Android SDK and
  Gradle are installed, otherwise leaves a ready-to-build project.

See [Build targets](docs/BUILD_TARGETS.md) for outputs, host requirements and
verification commands.

## Build commands

```bash
# Standalone executable next to the source: hello/main.coal -> hello/main
charcoal build hello

# Choose the output path
charcoal build hello/main.coal -o dist/hello

# Portable bytecode (no launcher, no native code)
charcoal build hello/main.coal --emit bytecode -o dist/hello.coalc
charcoal run dist/hello.coalc
```

`charcoalc build --bytecode` remains available as a compatibility alias for
building a standalone executable.

## ASCII-LOGO example

`examples/ascii_logo` converts a PNG/JPG to ASCII, Unicode blocks or Braille in
pure CharCoal (the shell launcher only forwards arguments):

```bash
./examples/ascii_logo/ascii-logo examples/ascii_logo/logo.png --braille --width 40
./examples/ascii_logo/ascii-logo examples/ascii_logo/logo.jpg --width 60 --out logo.txt
./scripts/package-ascii-logo.sh   # deterministic archives + SHA-256
```

## Tests

`charcoal test` runs every `.coal` file under the project's `tests/` directory:

```bash
charcoal test hello
```

Use `assert(condition)` and `assert_eq(left, right)` in test files. A failed
assertion is `CHC306`; the runner prints the source frame, then a summary such
as `2 passed; 1 failed`, and exits `1` if anything failed.

## Catching errors

Runtime errors and explicit `throw` values can be caught. A caught runtime error
arrives as a readable string such as `CHC301: division by zero`.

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
show "Hello, CharCoal!"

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

Async functions return a future. CharCoal 1.2 uses a cooperative scheduler:
the body runs as a scheduled task, `await` suspends until the future is ready,
`pending()` never completes by itself, and `cancel(future)` stops a task and
the future it is waiting on. Errors escaping a task are stored in its future
and re-raised at `await`; a rejected future that is never awaited raises
`CHC307` when the program ends.

```coal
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
  show "cancelled"     # CHC308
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

CharCoal accepts a more natural spelling for the parts beginners usually find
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

CharCoal is beginner-first and agent-first: `for each` removes manual index
setup, blocks do not need punctuation, and `charcoal check --json` returns
machine-readable diagnostics for tools and agents.

Source files use the `.coal` extension.

## Diagnostics

| Code | Meaning |
| --- | --- |
| `CHC001` | Lexer error: invalid token, indentation, or unterminated string |
| `CHC002` | Parser error: expected token or malformed statement |
| `CHC003` | Unknown name |
| `CHC201`–`CHC204` | Resolver / compiler errors |
| `CHC301` | Arithmetic error, overflow, division by zero, or fuel exhaustion |
| `CHC302` | Type mismatch or wrong arity |
| `CHC303` | Call-depth limit |
| `CHC304` | Index or key out of range |
| `CHC305` | Invalid regular expression |
| `CHC306` | Assertion failed |
| `CHC307` | Uncaught `throw` / `raise` value |

Every diagnostic includes English and Arabic text. The CLI prints a Rust-style
code frame with the source line and caret:

```text
error[CHC301]: division by zero
  --> app.coal:2:1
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
| `charcoal-syntax` | Source maps, tokens, lexer, AST, parser, diagnostics |
| `charcoal-pkg` | `charcoal.toml` manifest parsing and project discovery |
| `charcoal-semantic` | Name resolution |
| `charcoal-bytecode` | Bytecode model, compiler, verifier and serialization |
| `charcoal-vm` | Heap, GC, call frames and bytecode execution |
| `charcoal-std` | Native standard-library functions |
| `charcoal-runtime` | Host facade (`compile_source`, `run_source`, `run_module`) |
| `charcoal-cli` | `charcoal` and `charcoalc` binaries |
| `charcoal-conformance` | Conformance-case loader and runner |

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
