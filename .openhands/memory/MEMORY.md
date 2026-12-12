# CharCoal (charcoal-v3) project memory

- Rust workspace at `/workspace/project/charcoal-v3`; crates: charcoal-syntax, charcoal-semantic, charcoal-bytecode, charcoal-vm, charcoal-std, charcoal-runtime, charcoal-cli, charcoal-conformance (+ future engine/pkg/wasm/robotics/ffi).
- M1a native core is complete (plan `.superpowers/sdd/2026-12-11-charcoal-v3-m0-m1a-native-core/`, tasks 1–19 ledgered). Latest functional commit `3ebe06c`; lockfiles `6ec9ec7`.
- `cargo test --workspace`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `bash scripts/m1a-acceptance.sh` pass. 25 conformance cases pass.
- Tooling: `charcoal new <dir>`, `run`, `check`, `build`, `test`, `repl`; `run`/`check`/`build` use `charcoal.toml` `entry` (fallback `main.coal`), work from nested dirs, and accept a project directory. `charcoal build` emits a standalone executable by default (`--emit bytecode` for `.coalc`); `charcoal run app.coalc` executes bytecode. `charcoalc build --bytecode` is a legacy executable-build alias.
- `charcoal-pkg` parses `charcoal.toml` (`name`, `version`, `entry`) and finds the project root. `charcoal test` recursively runs `tests/**/*.coal`; `assert(condition)` / `assert_eq(left, right)` raise `CHC306`, and the runner prints per-file ok/FAILED plus `N passed; M failed`.
- Natural aliases: `function`/`method` = `func`/`fn`; `otherwise` = `else`; `then` is optional after `if`/`while` conditions.
- Exceptions: `try { } catch err { }`, `throw`/`raise`. VM keeps a handler stack and unwinds frames on errors; caught runtime errors become strings (`CHC301: ...`), thrown values keep type. `return`/`break`/`continue` clean handlers. Uncaught throw = `CHC307`. `RunFailure` preserves stdout written before runtime errors.
- Natural-language English syntax (no Arabic syntax): `fn`/`ret`, optional colons, `;`, braces or indentation, `set x to v`/`let x be v`, `repeat n times`, `for each x in xs`, `for i from a to b` (inclusive, desugars to `range(a, b + 1)`), `loop { }`, and comparisons `is`, `is not`, `is greater/more than`, `is less than`, `is at least/most`, `equals`, plus `&&`/`||`/`!`.
- Parser recovers at statement boundaries after an error (does not consume newline/`}`/`;` as a missing expression), so one typo does not cascade or swallow the next statement.
- Regex stdlib natives backed by the `regex` crate: `matches(text, pattern)`, `find(text, pattern)` (first match or null), `replace(text, pattern, replacement)` (all matches); invalid pattern is `CHC305`.
- CLI: `cargo run -p charcoal-cli --bin charcoal -- run examples/hello.coal`; `charcoalc build --bytecode <src> -o <app>` produces a self-contained launcher by appending `[bytecode][u64 len][CHARCOALBUNDLE...]`.
- Parser quirks fixed in M1a: top-level control-flow bodies must be compiled with `top=true` (otherwise assignments become locals); `for` emits `index < iter.len` in that order; `xs[1]` is an index only when `[` is adjacent to the previous token (so `len [1,2]` is a call); `abs -4` is parsed as a call argument when `-` is adjacent to the number.
- `charcoal-cli` integration tests run with cwd `crates/charcoal-cli`, so `crates/charcoal-cli/examples/hello.coal` mirrors root `examples/hello.coal`.
- Runtime diagnostics: CHC003 unknown name, CHC301 arithmetic/overflow/fuel, CHC302 type/arity, CHC303 call depth, CHC304 index/key, CHC305 invalid regex. All runtime errors carry English + Arabic text.
- CLI diagnostics are Rust-style code frames (`error[CODE]`, `--> file:line:col`, source line + caret, Arabic line, hint/stack). `Diagnostic` now has `line: Option<u32>`; runtime errors map the VM line back to a source span via `compile_with_source`. Runtime diagnostics include `stack: main -> fn` and work in bundles as `--> <bundle>:line` (no column). Exit codes: 0 success, 1 user error, 2 tool failure.

- GitHub: private repo `yk445kauod-coder/charcoal` at https://github.com/yk445kauod-coder/charcoal (created 2026-12-11); kept as remote `charcoal-old`.
- **Primary repo:** private `yk445kauod-coder/charcoal-v3` at https://github.com/yk445kauod-coder/charcoal-v3 (created 2026-12-12). `origin` points here. Token is in `~/.charcoal-github-token` (0600, outside the repo); never commit it.

## CharCoal Studio + modules (2026-12-11)
- **`use name` modules are engine-level.** `Project::expand_source` replaces leading `use`
  lines with blank lines, recursively prepends `packages/<name>.coal` (also `src/`, root,
  package `main.coal`, dotted names map to directories), and records line segments so
  diagnostics map back to the imported file/line. Duplicate imports are skipped; depth 16.
- **CLI and IDE share it:** `charcoal run/check/test` and `/api/run|check` call
  `Project::run_source/check_source`; `LocatedDiagnostic { file,line,column,end_column }`
  is the DTO. Package panel install writes `packages/<name>.coal` and updates the manifest.
- **Package catalog** lives in root `packages/` (`catalog.tsv` + 106 `.coal` files, 1,012
  functions). `charcoal-pkg/build.rs` embeds every source into `OUT_DIR/bundled.rs`; the IDE
  and CLI both use `charcoal_pkg::PackageManager` (install/remove/search/lockfile).
- **Studio ports:** Rust API `:12001`, Vite `:12000` with `server.allowedHosts: true`
  (Vite blocks work-host names otherwise). `charcoal-ide <project-root>`.
- **Active-tab bug fixed:** `openFile` must not depend on `openFiles`; the mount effect
  re-ran and reset the active tab to `main.coal`. It now uses `openFilesRef` and functional
  dedupe. Diagnostics click opens the diagnostic file first, then positions the editor.
- `npm run build` in `ide/` succeeds; full `cargo test --workspace`, clippy, fmt, and
  `scripts/m1a-acceptance.sh` pass.

## Packages, frameworks, plugins, standalone Studio (2026-12-11)
- **`charcoal-pkg`** is the single source of truth: `catalog()`, `PackageManager`, `Manifest`,
  `Lockfile` (`charcoal.lock`, FNV-1a checksums), `frameworks()`, `plugins()`.
  `charcoal pkg install <name>` copies `packages/<name>.coal`, updates `[dependencies]`, and
  rewrites the lockfile. All 106 catalog packages install cleanly.
- **Frameworks** live in `frameworks/<name>/` (`blank`, `cli`, `web`, `ai`, `robotics`, `game`);
  `charcoal new <dir> --framework web` installs deps and copies `plugins/format.coal` +
  `plugins/lint.coal`. `blank` keeps the old `Hello from <project>!` greeting so CLI tests pass.
- **Plugins** live in `plugins/` (`format`, `lint`, `trace`) and export `<name>_<hook>`;
  hooks are `on_start`, `on_run`, `on_build`. `charcoal plugin add/remove/run`.
- **Studio API** exposes `/api/frameworks`, `/api/plugins`, `/api/plugins/add|remove`; the UI has
  a searchable 106-package panel plus an ecosystem panel (frameworks/plugins tabs).
- **Standalone Studio:** `crates/charcoal-ide/build.rs` embeds all files from `ide/dist` into
  the binary and `assets::serve` is the Axum fallback. Run `npm --prefix ide run build` before
  `cargo build -p charcoal-ide` or the binary has no UI. `charcoal studio --project ...`
  launches the sibling `charcoal-ide` binary; `scripts/package-studio.sh` builds the archive.
- **Never add `ide/dist` or `dist/` to git** (15MB/44MB artifacts); both are gitignored.

## Terminal UI (2026-12-12)
- `crates/charcoal-cli/src/tui.rs` is a ratatui/crossterm full-screen REPL: syntax
  highlighting, history, scrollable output, project/package sidebar, F1 help overlay, `:project`,
  `:packages`, `:load`, `:clear`, `:quit`.
- `charcoal` with no args, `charcoal repl`, or `charcoal tui` opens it; `--plain` keeps the
  line REPL, and non-TTY stdin/stdout falls back automatically.
- Enter submits unless the buffer has an open `{` or ends with `:`; Ctrl+J always inserts a newline.
- TUI tests use `ratatui::backend::TestBackend`; a pty smoke test verified `show 7 * 6` renders `42`.

## TUI tabs (2026-12-12)
- Four tabs: REPL, Packages, Frameworks, Plugins. `F2/F3` cycle; `Ctrl+1..4` jump;
  `Ctrl+R/P/F/G` direct; `Tab/Shift+Tab` outside the REPL; `Esc` returns to the REPL.
- Packages tab filters the 106-package catalog with `/`, installs with `i`/Enter and removes
  with `r`. Frameworks tab is read-only metadata. Plugins tab adds/removes/toggles with
  `a`/`r`/`t` via `charcoal_pkg::plugins` helpers.
- TUI actions are pty-tested: package install updated `charcoal.toml` + `packages/<name>.coal`;
  plugin add/toggle/remove updated `[[plugins]]` and deleted `plugins/<name>.coal`.

## TUI preview + async basics (2026-12-12)
- **Preview assets:** `preview/index.html` is a static interactive gallery of four real 140×40
  TUI captures (`repl`, `packages`, `frameworks`, `plugins`) plus `preview/*.png` screenshots.
  Captured with tmux `capture-pane -p -e`, converted from SGR to HTML spans, screenshotted with
  headless Chromium. Serve with `python3 -m http.server 12000 --directory preview`; public
  work-host root maps to it. Query `?tab=packages` opens a specific capture.
- **Sidebar fix:** the TUI sidebar still said `:packages installed packages`; it now lists
  `:packages`, `:frameworks`, `:plugins` as catalogs.
- **Async is eager in M1:** `async func` compiles to `MakeAsyncFunction`; calling it runs the
  body immediately and wraps the result in `Object::Future`; `await` compiles to `Op::Await`
  and unwraps a future (identity for non-futures). Async methods work; constructors pass
  `is_async=false` so `init` still returns the instance. `Future` is GC-traced and serialized.
- **Next real step:** replace eager futures with the cooperative scheduler; `await` should yield,
  not just unwrap. Keep syntax stable.
- Test suite is now **101 passed, 0 failed**; clippy still only the 2 `charcoal-std` range warnings.

## 1.0 audit (2026-12-12)
- Audit/roadmap/spec: `docs/CHARCOAL_1_0_AUDIT.md`, `docs/CHARCOAL_1_0_ROADMAP.md`,
  `docs/LANGUAGE_SPECIFICATION.md`. Current gate: 107 tests, clippy `-D warnings`,
  acceptance script all pass. **Not 1.0-ready.**
- Fixed: exception payload missing from GC roots (dangling ObjId), CRLF lexing,
  unverified `.coalc` execution (runtime now calls `verify`), `hex_decode` panic on
  even-byte/odd-char input, JSON recursion, silent drop of functions/classes inside
  top-level blocks. Verifier now checks arity<=locals, main arity 0, global/property
  indices, final Return.
- **Post-audit hardening (commits `167d418`, `4f96687`, `ae6429c`, `89a97f0`, `5519496`, `b995fd4`; 164 tests):** list/dict equality is now
  structural and cycle-safe; dict index assignment accepts non-integer keys; `pkg verify`
  re-hashes installed packages and detects stale lockfiles; `await` in a sync function is
  `CHC204`; heap (1M objects), string (64 MiB), collection (1M items) and text (64 MiB)
  caps are enforced; `gcd`/`lcm` reject `i64::MIN`; `random_int` handles the full range;
  shifts reject counts outside 0..=63; `base64_decode` rejects a lone trailing char.
  Package versions must match the catalog; `pkg update` validates every
  dependency before writing; manifest names/plugin paths are path-safe; `use`
  imports and Studio file paths reject absolute/parent/symlink escapes; project
  entries/manifests must stay inside the canonical root; package files and test
  discovery are contained too.
- Remaining P0: verifier is linear/CFG-insensitive; TryBegin/TryEnd unpaired; no wall-clock
  or native-work cap; `input` has no CLI host; compile-without-resolve duplicate proto
  misalignment; eager async futures. Full list in roadmap.

## 1.0 quality pass (2026-12-12, latest `4636abf`)
- **Validation baseline:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` (**191 passed**), `bash scripts/m1a-acceptance.sh`, and
  `python3 scripts/bench.py --check` all pass.
- **Docs shipped:** installation, getting-started, language/stdlib/CLI/modules/runtime/bytecode/
  security/contributing, LSP, debugger, formatter, Studio packaging. README links them; roadmap
  P2 is complete except future hover/rename/references.
- **LSP:** `crates/charcoal-lsp` is dependency-free JSON-RPC over stdio (`charcoal lsp` or
  `charcoal-lsp`). Full sync; compiler diagnostics; completion (keywords, builtins, document
  identifiers); go-to-definition in the current file and through leading `use` imports
  (nested, packages/plugins, depth 16, cycle/escape rejection). UTF-16 positions.
- **Debugger:** `charcoal debug [--break N] [--fuel N]`. VM hook (`set_debug_hook`) runs before
  each instruction; snapshots expose function/global/local/stack/backtrace. Pauses on line
  change, supports c/n/bt/l/g/p/b/h/q. Stop returns `CHC303`; CLI exits 0.
- **Formatter/linter:** `charcoal fmt [--check]` normalizes CRLF, trailing whitespace and final
  newline; AST-preservation and idempotence tests. `charcoal lint [--json]` reports compiler
  diagnostics plus CHC900-903. Directory walks skip packages/plugins/target/.git/node_modules.
- **CLI:** `charcoal version [--json]` prints `bytecode_format`; `charcoal debug`; `fmt`; `lint`;
  `lsp`. Studio rejects cross-origin requests unless `CHARCOAL_IDE_CORS=1`, and reports bind
  failures instead of panicking.
- **Editors:** `editors/vscode` (TextMate + language config), `editors/nvim` (coal syntax +
  ftdetect), `editors/sublime/CharCoal.sublime-syntax`.
- **Benchmarks:** `scripts/bench.py` now covers arithmetic, recursion, strings, collections,
  dictionaries, classes and module loading; baseline in `benchmarks/baseline.json`.
- **Studio packaging:** `scripts/package-studio.sh` uses `npm ci`, builds `charcoal`, `charcoal-ide`
  and `charcoal-lsp`, includes docs/examples, writes a deterministic tar.gz (`--sort=name`,
  fixed mtime, `gzip -n`) and SHA-256. Repeated runs produced the same checksum.
