# CharCoal

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="ide/public/logo-wordmark-dark.svg">
    <img src="ide/public/logo-wordmark.svg" alt="CharCoal" width="360">
  </picture>
</p>

**CharCoal** is a complete, beginner-friendly programming language with a native Rust core, a portable stack-based bytecode VM, a tracing garbage collector, and bilingual (English + Arabic) diagnostics.

CharCoal is the language. The **tools** are separate: the `charcoal` command-line
compiler and runtime, the `charcoal-ide` editor, the language server, the debugger
and the package manager. A program built with CharCoal embeds its own runtime; it
does not need CharCoal, Rust, Python, Node or any other language installed to run.

## Status

The **M1a native core**, **M1b classes**, **M2 modules**, **cooperative async**, **memory limits** and **CharCoal IDE** are complete:

- UTF-8 lexer, parser, resolver, bytecode compiler and verifier
- GC-backed stack VM with arithmetic, control flow, functions, recursion, lists, dictionaries and Unicode strings
- Classes, instances, `me`, `init` and single inheritance
- Cooperative async scheduler: lazy futures, suspend/resume, `pending()`/`cancel()`, rejection (`CHC307`), cancellation (`CHC308`) and deadlock (`CHC309`) diagnostics
- `try`/`catch` exception handling with `throw`/`raise`
- `match` statements with literal patterns and an optional `else`/`_` arm
- Natural-language aliases for comparisons, loops, assignment, functions and classes
- 190 native functions covering numbers, text, lists, dictionaries, encoding, JSON, time, math, anti-aliased graphics (shapes, Arabic text, images) and a native window
- `chart` and `ui` packages: line/bar/scatter charts and immediate-mode widgets (panel, label, button, slider, checkbox)
- 64 MiB heap cap with byte accounting and a fuel budget (`CHC301`/`CHC310`)
- Host I/O: `read_file`, `write_file`, `file_exists`, `env`, `args` and `sleep` (native), with clear errors in the browser
- Ed25519-signed registry indexes and package signature verification
- AI/ML packages: vectors, linear models, k-NN, metrics, NLP, matrices, statistics and probability
- `charcoal new`, `run`, `check`, `build`, `test`, `repl`, `pkg`, `framework` and `plugin`
- `charcoal debug` breakpoint REPL and `charcoal dap` with conditional
  breakpoints, hit conditions, logpoints, expression evaluation, variable
  editing, real step-in/step-out and pause
- `charcoal.toml` projects with a configurable entry file
- Standalone executables and portable `.coalc` bytecode files
- Project-local modules with `use mathx`; installed packages are copied to `packages/<name>.coal`
- Code-frame diagnostics with line/column, Arabic text, hints and runtime stack traces
- CharCoal IDE: Monaco editor, file tree, run/check, problems, packages, AI assistant
- IDE build targets: standalone Windows/Linux/macOS apps, Web dist, WASM and Android APK scaffolding
- 53 conformance cases, bilingual diagnostics and fuzz targets

## Install a release

Prebuilt packages include the CLI, IDE and LSP. They do **not** require Rust,
Node, Python or any other language runtime on the target machine.

Linux and macOS:

```bash
curl -fsSL -H "Authorization: Bearer $GH_TOKEN" -o install.sh https://raw.githubusercontent.com/yk445kauod-coder/charcoal-lang/main/scripts/install.sh
bash install.sh --version 2.1.0 --add-to-path
```

Windows PowerShell:

```powershell
Invoke-WebRequest https://raw.githubusercontent.com/yk445kauod-coder/charcoal-lang/main/scripts/install.ps1 -Headers @{ Authorization = "Bearer $env:GH_TOKEN" } -OutFile install.ps1
powershell -ExecutionPolicy Bypass -File .\install.ps1 -AddToPath
```

The `--add-to-path` / `-AddToPath` option appends the install's `bin` directory
to your shell or user PATH. Without it, the installer prints the directory to
add manually. For the private repository, set `GH_TOKEN` (or `GITHUB_TOKEN`)
before running the installer.

You can also download an archive from the releases page, extract it, and run
`./install.sh --add-to-path` (Linux/macOS) or
`powershell -ExecutionPolicy Bypass -File .\install.ps1 -AddToPath` (Windows).

## Quick start

```bash
cargo build -p charcoal-cli --bins

./target/debug/charcoal new hello
./target/debug/charcoal run hello
./target/debug/charcoal check hello
./target/debug/charcoal test hello
./target/debug/charcoal repl
```

`charcoal run`, `check` and `build` default to the manifest entry (or
`main.coal`), work from nested directories, and accept a project directory as
well as a file.

A new project contains `charcoal.toml`:

```toml
name = "hello"
version = "0.1.0"
entry = "main.coal"
```

Set `entry` to any relative path inside the project, for example
`src/main.coal`.

## AI and machine learning

CharCoal ships beginner-friendly AI packages written in pure CharCoal. Install
them into a project with `pkg`:

```bash
charcoal new ml
cd ml
charcoal pkg install ai_vector ai_linear ai_knn ai_metrics ai_nlp
```

```coal
use ai_linear

model = ai_linear_fit([1, 2, 3, 4, 5], [3, 5, 7, 9, 11])
show ai_linear_predict(model, 10)   # 21
```

The catalog also includes matrices (`matrix_*`), statistics (`stats_*`) and
probability (`probability_*`). Start with `docs/AI_GUIDE.md`, or run the
self-contained examples `examples/ml_linear.coal` and `examples/ml_knn.coal`.

## Terminal UI

Run `charcoal` with no arguments, or `charcoal repl` (alias `charcoal tui`), to open the
full-screen terminal UI. It gives you a syntax-highlighted source pane, scrollable output,
project/package status, history and command help.

```bash
charcoal
charcoal repl
charcoal tui
charcoal repl --plain   # simple line-oriented REPL for scripts or minimal terminals
```

Inside the UI:

| Key | Action |
| --- | --- |
| `Enter` | Run the current source |
| `Ctrl+J` | Insert a newline (useful for multi-line functions) |
| `Up` / `Down` | Walk through submitted history |
| `PgUp` / `PgDn` | Scroll output |
| `F1` | Toggle the help panel |
| `F4` | Toggle the large / compact header |
| `Ctrl+L` | Clear output |
| `Ctrl+C` | Quit (or clear the current input) |

On terminals at least 90 columns wide and 32 rows tall the header shows the
Braille **CHARCOAL** wordmark; smaller terminals get the compact four-line
header. `:logo` reprints the wordmark and `F4` / `:header` toggles the header.

The UI has four tabs: **REPL**, **Packages**, **Frameworks** and **Plugins**. Press `F2` /
`F3` to move between them, `Ctrl+1` … `Ctrl+4` to jump directly, or `Tab` / `Shift+Tab`
outside the REPL.

In **Packages**, press `/` to filter the 38-package catalog, `↑` / `↓` to select a package,
`i` to install it and `r` to remove it. **Frameworks** shows the six built-in scaffolds and
the command to create one. **Plugins** shows `format`, `lint` and `trace`; `a` adds one,
`r` removes it and `t` toggles it.

Commands start with `:`: `:help`, `:clear`, `:logo`, `:header`, `:project`,
`:packages`, `:frameworks`, `:plugins`, `:load <file>` and `:quit`. If stdin/stdout is not a terminal, CharCoal automatically falls back to the plain
REPL.

## Engineering status

CharCoal **3.2.3** is tagged and released. Prebuilt archives for Linux
(x86_64 and aarch64), Windows and macOS (Intel and Apple Silicon) are on the
[releases page](https://github.com/yk445kauod-coder/charcoal-lang/releases/tag/v3.2.3).
The parser depth fix and installer signature verification on `main` are newer
than the v3.2.3 binaries and are queued for a v3.2.4 patch release.

The audit, release gate and language specification are in:

- `docs/RELEASE_1_0.md` — 1.0 engineering report and release evidence
- `docs/CHARCOAL_1_0_AUDIT.md` — evidence-based feature status and fixed defects
- `docs/CHARCOAL_1_0_ROADMAP.md` — P0–P3 plan and 1.0 acceptance gate
- `docs/LANGUAGE_SPECIFICATION.md` — normative behavior, including limitations
- `docs/PRODUCTION_READINESS.md` — measured gates and remaining blockers
- `spec/` — grammar, bytecode, diagnostics and decision records

The workspace passes `cargo fmt`, clippy with `-D warnings`,
`cargo test --workspace` (378 tests), `scripts/m1a-acceptance.sh`,
`scripts/bench-for.sh` and `scripts/bench.py --check`. The browser target
supports GET through `web_fetch`, POST through `web_post`, and
GET/POST/PUT/PATCH/DELETE/HEAD through `web_request`; generated pages carry a
Content-Security-Policy meta tag. `scripts/bench-index.sh` records the
still-open list-index and dictionary-lookup budgets.

A static, interactive preview of the four tabs with real terminal captures is in
`preview/index.html`; the PNG captures are `preview/repl.png`, `preview/packages.png`,
`preview/frameworks.png` and `preview/plugins.png`.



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
# dist/charcoal-2.1.0.tar.gz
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

## Documentation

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

## License

MIT OR Apache-2.0.
