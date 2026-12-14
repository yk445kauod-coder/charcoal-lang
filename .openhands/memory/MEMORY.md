# CharCoal (charcoal-lang) project memory

- Rust workspace at `/workspace/project/charcoal-v3`; canonical private repo
  `github.com/yk445kauod-coder/charcoal-lang`, branch `main`. The old
  `charcoal-v3` remote is kept for history. Token is in
  `~/.charcoal-github-token` (0600, outside the repo); never commit it.
- Current gate: `cargo test --workspace` (230 passed), `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `bash scripts/m1a-acceptance.sh`, `python3 scripts/bench.py --check`.
- Source cargo with `. /workspace/.cargo/env`. Debug binaries:
  `target/debug/charcoal`, `target/debug/charcoal-ide`.

## 1.0.0 release (2026-12-13)
- Tag `v1.0.0` and GitHub release:
  https://github.com/yk445kauod-coder/charcoal-lang/releases/tag/v1.0.0
  Assets: linux-x86_64, linux-aarch64, windows-x86_64, macos-arm64,
  macos-x86_64, each as `.tar.gz` + `.zip` + `.sha256` (20 assets), verified.
- Every archive bundles `bin/charcoal`, `bin/charcoal-ide`, `bin/charcoal-lsp`,
  docs, `install.sh`/`uninstall.sh`, `install.ps1`/`uninstall.ps1`. The Unix
  installer supports `--add-to-path`; the PowerShell one supports `-AddToPath`.
  Packaged binaries are native and need no Rust/Node/Python.
- `scripts/package-ide.sh` now honours `CHARCOAL_BIN_DIR`, `SKIP_CARGO_BUILD=1`,
  `SKIP_NPM_BUILD=1` and `CHARCOAL_ASSET_SUFFIX` so prebuilt cross-compiled
  binaries can be packaged without cargo. Cross-compilation used
  `cargo zigbuild` for Windows and both macOS targets.
- The release workflow cross-compiles `aarch64-apple-darwin` on
  `macos-15-intel`; the arm64 runner (`macos-14`) was cancelled before starting
  on this private repo. `scripts/package-studio.sh` honours `CHARCOAL_TARGET`.
- macOS ships bash 3.2: an empty array expanded under `set -u` aborts
  (`TARGET_FLAGS[@]: unbound variable`). Use a plain string for optional args.
- Publishing uses `gh release` (not `softprops/action-gh-release`); the latter
  job failed before a runner was assigned. If Actions jobs fail in ~1–4s with
  `runner_id: 0`, suspect the account's Actions spending limit, not the YAML.
- Manual fallback used for v1.0.0: cross-build locally, package with
  `scripts/package-ide.sh`, then `gh release create/upload`. GitHub Actions
  jobs for this account fail before a runner is assigned (runner_id 0), so CI
  green is not a release prerequisite; see `docs/RELEASING.md`.
- Private release assets 404 on the browser download URL even with a bearer
  token. Use the API asset URL with `Accept: application/octet-stream`, or
  `gh release download`. `scripts/install.sh` does this when `GH_TOKEN`/
  `GITHUB_TOKEN` is set; otherwise it uses the public browser URL.

## Architecture
- Crates: `charcoal-syntax` (lexer/parser/AST/shared formatter and lint), `charcoal-semantic`,
  `charcoal-bytecode`, `charcoal-vm` (stack VM, GC, budgets), `charcoal-std`,
  `charcoal-runtime`, `charcoal-cli`, `charcoal-lsp`, `charcoal-conformance`,
  `charcoal-pkg`, `charcoal-engine`, `charcoal-wasm`, `charcoal-robotics`,
  `charcoal-ffi`, `charcoal-ide`.
- `charcoal build` emits a standalone executable by default (`--emit bytecode` for
  `.coalc`); `charcoal run app.coalc` runs bytecode. `charcoalc build --bytecode`
  is the legacy alias.
- `use name` modules are expanded by `Project::expand_source` from base,
  `packages/`, `plugins/`, root, package `main.coal`; dotted names map to dirs.
  Diagnostics map back to imported file/line.
- Parser gotchas: top-level control-flow bodies compile with `top=true`; `xs[1]`
  is an index only when `[` is adjacent; `len [1,2]` is a call; `abs -4` treats
  `-` adjacent to a number as its argument. Parser recovers at statement
  boundaries.
- Runtime diagnostics: CHC003 unknown name, CHC301 arithmetic/overflow/fuel,
  CHC302 type/arity, CHC303 call depth, CHC304 index/key, CHC305 invalid regex,
  CHC306 assertion, CHC307 uncaught throw. English + Arabic messages, Rust-style
  code frames, exit codes 0 success / 1 user error / 2 tool failure.
- Fuel exhaustion is fatal; heap/string/native-work budgets are enforced.
  `TryBegin`/`TryEnd` are paired and frame-guarded. GC stress tests cover
  dict/class/instance/Future cycles.

## CLI and language
- Natural English aliases: `function`/`method` = `func`/`fn`, `otherwise` = `else`,
  `ret`, optional `then`/colons/semicolons, braces or indentation,
  `set x to v`/`let x be v`, `repeat n times`, `for each x in xs`,
  `for i from a to b` (inclusive), `loop`, `is`/`is not`/comparisons, `&&`/`||`/`!`.
- Exceptions: `try { } catch err { }`, `throw`/`raise`; caught runtime errors
  become strings, thrown values keep type. `return`/`break`/`continue` clean handlers.
- `charcoal test` runs `tests/**/*.coal`, supports `--filter TEXT` and `--json`
  (`{"passed":N,"failed":N,"tests":[{"name":"tests/a.coal","status":"ok"}]}`).
- `charcoal doctor [--json]` checks version, manifest, entry, lockfile, tests,
  packages and signatures. `charcoal pkg list/search/info/verify --json` expose
  catalog metadata and verification counts; `charcoal lint --fix` applies the
  whitespace-only formatter before reporting.
- `charcoal fmt` only normalizes CRLF/trailing whitespace/final newline; shared
  `charcoal_syntax::format_source`. Tests prove AST and significant-token
  preservation. `charcoal lint` reports CHC900–CHC903.
- TUI: `charcoal`/`repl`/`tui`; tabs REPL, Packages, Frameworks, Plugins.
  `--plain` keeps line REPL; non-TTY falls back.

## Packages
- Root `packages/` has `catalog.tsv` + 106 `.coal` packages / 1,012 functions.
  `charcoal-pkg/build.rs` embeds sources into `OUT_DIR/bundled.rs`.
- `charcoal.lock` uses BLAKE3 checksums. `pkg install/remove/update` validate all
  dependencies before writing; `pkg verify` checks lock, versions, checksums and
  path containment (symlinks rejected).
- Namespace rule: install parses top-level `func`/`class` exports with the real
  parser and rejects collisions with another installed package; nested names are
  private. Catalog-wide uniqueness is tested.
- `charcoal.toml` `trusted_keys` holds 64-hex Ed25519 public keys. `pkg sign`
  writes `packages/<name>.coal.sig`; `pkg trust/untrust/keys` manage the ring.
  With keys configured, `pkg verify`/`doctor` require a valid signature for every
  dependency; no keys means signatures are ignored.
- Framework templates: `blank`, `cli`, `web`, `ai`, `robotics`, `game`.
  Plugins: `format`, `lint`, `trace`, hooks `on_start`, `on_run`, `on_build`.

## LSP and Studio
- `charcoal lsp`: hand-written framing, full sync, diagnostics, completion,
  definition, hover, references (skip strings/comments), rename, document
  formatting, semantic tokens (UTF-16 lengths), style warnings CHC900–CHC903,
  `source.fixAll` formatting, `source.organizeImports` for leading `use` blocks
  and a style quick fix. Semantic quick fixes remain future work.
- `charcoal dap` speaks Debug Adapter Protocol: launch, per-file breakpoints
  (including imports), continue/line stepping, stack traces, scopes, variables
  and global `evaluate`. It reuses the VM debug hook. `last_line` must track
  file+line, not just line, or identical line numbers in different modules
  suppress a breakpoint.
- Studio: Rust API `:12001`, Vite `:12000`, `server.allowedHosts: true`.
  `crates/charcoal-ide/build.rs` embeds `ide/dist`; run `npm --prefix ide run build`
  before `cargo build -p charcoal-ide`. Never commit `ide/dist` or `dist/`.
  Default CORS off; `CHARCOAL_IDE_CORS=1` for Vite dev.
- `scripts/package-studio.sh` builds deterministic tar.gz + SHA-256; handles
  Windows `.exe`; `SKIP_NPM_INSTALL=1` skips npm.

## Release and signing
- `.github/workflows/release.yml` builds linux-x86_64, windows-x86_64,
  macos-arm64 (`macos-14`), macos-x86_64 (`macos-15-intel`); packages Studio,
  smoke-tests, renames assets, writes `.sha256`, optionally signs.
- `charcoal keygen [--out DIR] [--force]` writes `charcoal-signing.key`
  (PKCS#8 Ed25519 hex, mode 0600) and `.pub`. `charcoal sign FILE [--key]
  [--output]` writes JSON `.sig` with algorithm/public key/signature/BLAKE3.
  `charcoal verify FILE [--signature] [--public-key]` verifies both; pinning the
  public key is required for trust.
- Release workflow signs when repo secret `CHARCOAL_SIGNING_KEY` is set; uploads
  `*.tar.gz.sig`. Publish `charcoal-signing.pub` for users to pin. Local
  end-to-end check: package, keygen, sign, verify, tamper -> exit 1. Package
  signatures use the manifest key ring and are checked by `pkg verify`/`doctor`.
- `scripts/install.sh` / `uninstall.sh` verify SHA-256; `docs/RELEASING.md` and
  `docs/PACKAGE_REGISTRY.md` cover the flow. A trusted registry key ring and
  automatic package-signature verification remain future work.

## Gotchas
- `charcoal_bytecode::VERSION` is not re-exported; use
  `charcoal_bytecode::module::VERSION`.
- `cargo build -p charcoal-cli --bin charcoal -p charcoal-ide` only builds named
  bins; use separate invocations.
- `compile()` without source stores line 1 for every op; debugger/LSP tests must
  use `compile_with_source`.
- CLI integration tests run with cwd `crates/charcoal-cli`, so
  `crates/charcoal-cli/examples/hello.coal` mirrors root `examples/hello.coal`.
- Python heredoc output in the terminal tool may show stray leading letters;
  verify files with `sed`/`cat -A` before assuming corruption.

## IDE build targets (2026-12-12)
- IDE activity bar "بناء التطبيق" calls `GET /api/build/targets` and
  `POST /api/build` (`crates/charcoal-ide/src/build.rs`). Targets: `exe`,
  `linux`, `macapp`, `wasm`, `web`, `apk`; native targets are marked unavailable
  off their host OS instead of mislabelling a binary.
- Native outputs append bytecode + length + `CHARCOALBUNDLE` to a sibling
  `charcoal` launcher; web writes `index.html` + `charcoal.wasm` + `app.coalc`;
  wasm writes runtime + `<name>.coalc`; APK writes a WebView Gradle project and
  auto-runs `gradle assembleDebug` only when Gradle exists.
- `crates/charcoal-ide/assets/charcoal_wasm.wasm` is embedded with
  `include_bytes!`; refresh via `scripts/build-wasm-runtime.sh` after VM/std
  changes, then rebuild `charcoal-ide`.
- Android package ids must not contain `-`: `android_identifier()` replaces
  non-alphanumerics with `_` and prefixes a digit-leading name.
- WASM exports `charcoal_run`/`charcoal_dealloc` are now `unsafe extern "C"`
  (clippy `not_unsafe_ptr_arg_deref`); JS callers are unaffected.
- Release package is `dist/charcoal-<version>.tar.gz` with `bin/charcoal`,
  `charcoal-ide`, `charcoal-lsp`; installer still accepts legacy
  `charcoal-studio-*` archives. Final gate: 236 tests, clippy clean,
  acceptance + bench pass.
## Graphics & UI (3.0.0, 2026-12-13)
- `charcoal-graphics` = tiny-skia 0.11 (AA shapes/paths) + cosmic-text 0.12
  (`default-features = false, features = ["std","swash"]` to drop native
  fontconfig and keep wasm working) + image 0.25 (png/jpeg). `Graphics` is the
  VM surface; `Vm::canvas()` returns an owned `Canvas` snapshot and
  `Vm::graphics()`/`graphics_mut()` expose the engine.
- 51 canvas natives (190 total): shapes incl. ellipse/round_rect/polygon,
  `canvas_text*` (Arabic shaping), push/pop/translate/scale/rotate, path
  begin/move/line/quad/cubic/close/fill/stroke, image load/from_base64/draw/
  scaled/save/get/set/resize/grayscale/blur/crop, `canvas_present`, window and
  input (`canvas_key_down`/`pressed`, `canvas_mouse_*`). `Host` gained default
  `present`, `window_open`, `key_down`/`pressed`, `mouse_*`.
- `charcoal run --window FILE` uses minifb 0.27: window is created lazily on the
  first `present`; headless creation failure closes the loop gracefully.
- Packages `chart` (bounds/axes/line/bar/scatter) and `ui` (inside/panel/label/
  button/slider/checkbox) → catalog 38 packages / 364 functions. Examples
  `examples/chart.coal`, `examples/ui.coal` (standalone, no `use`).
- WASM is ~5.3 MB (embeds the engine); web blits straight RGBA. Re-run
  `scripts/build-wasm-runtime.sh` after VM/std changes.
- Disk gotcha: `/workspace` is a 25G volume; `target/debug/incremental` can fill
  it and the linker then dies with `Bus error (signal 7)`. Fix:
  `rm -rf target/debug/incremental target/wasm32-unknown-unknown target/release`.
  Cargo never garbage-collects `target/`; there is no automatic cleaner.
- Gate: 303 tests, clippy `-D warnings`, fmt clean.

## 3.0.1 audit fixes (2026-12-14)
- Templates `web`/`robotics`/`game` depend only on existing packages
  (`web_url`, `robot_kinematics`, `game_grid`); `templates_scaffold_update_and_run`
  covers all six templates.
- `doctor` verifies every `charcoal.toml` dependency is installed; `pkg install`
  with no names runs `update_lock`; behavior tests compare exactly (floats 1e-6).
- `repeat`/`repeat_text` cap 0..=1,000,000 and report `CHC301`;
  `replace_literal` with an empty `from` is a no-op; `file_exists` includes dirs.
- Release notes come from the CHANGELOG section (`awk` in release.yml);
  `docs/MIGRATION.md` covers 2.0.0 removals and 3.0.x.
- Disk: the 25G `/workspace` fills with `target/`; build with
  `CARGO_TARGET_DIR=/tmp/charcoal-target` (overlay has 40G+). `ld` dies with
  `Bus error (signal 7)` when the volume is full.

## 3.0.2 portability (2026-12-14)
- Linux release binaries are built on `ubuntu-22.04` (glibc 2.35). Building on
  `ubuntu-latest` produced binaries requiring GLIBC 2.43, which fail on
  Debian 13 (glibc 2.41) and older. Always verify a released tarball runs
  (`./bin/charcoal --version`) before calling it done.

## DAP / LSP (2026-12-12)
- `charcoal dap`: conditional breakpoints, hit conditions, logpoints, `setVariable`,
  `evaluate` (globals/`local_N`/literals/operators), real `stepIn`/`stepOut`, and
  `pause`. Breakpoints are checked only on a mapped-line change; implicit returns
  use line 0 so they don't re-trigger breakpoints/logpoints at function/loop exit.
- `stackTrace` is top-frame first. VS Code extension registers the `charcoal`
  debug type and launches `charcoal dap`. LSP adds a missing-`}` quick fix.
- Verification: 253 tests, clippy `-D warnings`, fmt clean.

## Async semantics + public repo (2026-12-13)
- `yk445kauod-coder/charcoal-lang` is now **public** (verified anonymous clone).
  A classic PAT was used only for the visibility change; it was pasted in chat
  and must be revoked/rotated by the owner.
- `FutureValue` now has `rejected: bool`. Errors escaping an async frame are
  captured as rejected futures; caller `try/catch` does not see them until
  `await`; `await` rethrows the payload and flattens nested futures. GC traces
  rejected payloads. Still no scheduler/suspension/cancellation.
- Regression coverage: `crates/charcoal-runtime/tests/async.rs`,
  `crates/charcoal-vm/tests/heap.rs`, `tests/conformance/cases/async_rejection`.
- Post-1.0 hardening (2026-12-13): parser progress/depth guards (stray `}` no
  longer hangs; 64-level limit), equality depth guard (512, `CHC301`), RHS-first
  indexed/member assignment, `len` fields/methods, entry-import cycle seed,
  `CHC004` for malformed containers, collection-literal/JSON limits, and
  discarded rejected futures now throw `CHC307`. Full suite: **271 tests**.

## Repo study notes (2026-12-13, v1.0.0 tag)
- AI/ML angle is thin: the 5 `ai_*` packages are byte-identical copies of one
  vector/stat module (10 funcs) after prefix strip — no real KNN/regression/NLP.
  The `ai` framework just prints a dot product. See `2026-12-13.md`.
- Keywords `test`, `property`, `lambda`, `pass` are lexed but unhandled by the
  parser (reserved, do nothing).
- CLI panics on broken pipe (`charcoal pkg list | head`). `check` is static-only
  (no runtime errors; `--json` -> `[]`).
- Verified on this tag: build OK, **253 tests pass**, fmt + clippy clean.

## Language completeness (2026-12-13, pushed a01d0cf)
- `pass` is a no-op statement. `test`/`property`/`lambda` are no longer reserved
  (they were lexed but unimplemented); they parse as identifiers now.
- Undefined names are static `CHC003`: `resolve_with_known(program, known)` collects
  all declarations + `me`, then walks expressions. `resolve()` remains structural-only.
  Runtime supplies `known` from `Stdlib::native_names()`; never hardcode the native list.
- SIGPIPE: `charcoal_cli::install_broken_pipe_hook()` (panic hook, safe) makes
  `charcoal pkg list | head` exit 0 silently. Called from both CLI binaries.
- `$HOME` toolchain can vanish on environment reset while `target/` survives; reinstall
  with rustup. Stable 1.100 clippy wants `static NATIVES: &[(&str,u8,NativeFn)]`
  (no `'static` inside).
- Still deferred: closures, async scheduler, resource caps, package signing.
- Gate now: **258 tests**, fmt + clippy clean.

## Closures + numeric literals (2026-12-13)
- Closures: nested functions are allowed at any depth inside functions/methods
  (64-level guard); free variables propagate through intermediate functions.
  Capture is **by reference** via `Object::Cell` (shared cells), so counters,
  rebinding, self-recursion, captured `me`, and async nested functions work.
- Ops: `GetCell(u16)`, `MakeCell(u16)`, `MakeClosure(u32,u16)`,
  `MakeAsyncClosure(u32,u16)`; bytecode tags 48-51. `GetLocal` derefs cells,
  `SetLocal` writes through cells. GC traces cells and closure captures.
- Compiler free-var analysis: `collect_all_locals`, `collect_used_names`,
  `closure_captures`, `captured_locals`, `prepare_cells`; captured non-param
  locals are declared+`MakeCell` at entry, captured params wrapped at entry.
- Capture must use `GetCell`, not `GetLocal`: `GetLocal` derefs the cell, which
  would copy the value per closure and break counters/recursion.
- Numeric literals: decimal exponents (`1e3`), `0x/0b/0o`, `_` separators.
- Full suite: **265 tests**, clippy `-D warnings`, fmt clean. Built executables
  deserialize the new ops correctly.

## 1.1.0 release + cross-platform CI (2026-12-13)
- `v1.1.0` tag points at `8381448`; release workflow builds five targets and
  publishes with `gh release create ... --repo "$GITHUB_REPOSITORY"` (the
  publish job has no checkout, so `--repo` is required).
- Windows CI hung in `charcoal-ide` `android_scaffold_contains_web_assets_and_activity`
  because Gradle is installed on the runner and the test ran `gradle assembleDebug`.
  `build_apk(..., run_gradle)` now lets tests pass `false`; production passes `true`.
- macOS tempdirs live under `/var` but canonicalize to `/private/var`; Windows
  canonicalize returns `\\?\` verbatim paths. Canonicalize project roots and DAP
  breakpoint paths before comparing, and normalize test-runner output to `/`.
- Windows checkouts may convert conformance fixtures to CRLF: normalize `\r\n`
  in expected files and keep `tests/conformance/** -text` in `.gitattributes`.
- `cargo-deny`: allow `Zlib` and `CDLA-Permissive-2.0`; internal path deps need
  explicit `version = "1.1.0"` because wildcards are denied.
- Final gate: **265 tests**, clippy `-D warnings`, fmt, acceptance, bench max
  1.26x; CI (Linux/macOS/Windows/deny/fuzz) all green on `8381448`.

## 1.2.0 async scheduler, limits, signed registry (2026-12-13)
- Async is a cooperative single-thread scheduler in `charcoal-vm`:
  `FutureState::{Pending,Fulfilled,Rejected,Cancelled}`; `Frame.is_async`;
  `Task { frames, stack, future, waiting_on, resume, done }`.
  `run()` alternates `run_active` and `run_queue`; `Op::Await` returns
  `Flow::Suspend`; `finish_active`/`reject_active` settle the task future and
  wake waiters. `pending()`/`cancel()` natives; CHC308 cancelled, CHC309
  deadlock, CHC307 for a rejected future that is never awaited. `cancel`
  recursively cancels the future the cancelled task was waiting on.
- `Heap` tracks approximate live bytes (`object_size`, `alloc`, `replace`,
  `collect`, `recount`); `Vm::set_memory_limit` defaults to 64 MiB (CHC310).
  In-place mutations use `Heap::replace` so the byte count stays accurate.
- Native calls are charged to fuel (`native_cost`/`value_weight` for `range`,
  `repeat_text`, `repeat_list`, and argument sizes); `charge` returns CHC301.
- Registry signing: `RegistryEntry.signature`; `fetch_index_verified` checks
  `<index>.sig`; `verify_signature_document` accepts JSON or raw hex;
  `install_from_registry` writes `packages/<name>.coal.sig`; `file://`
  registries supported; `resolve_url` handles Windows drive paths.
- Default fuel is 100M; GC also triggers at half the heap cap so garbage does
  not cause CHC310. Conformance: async_suspend/cancel/cancel_chain/deadlock/drain/rejection/
  unobserved_rejection/nested_tasks/await_twice, closure_deep. Gate **276
  tests**, clippy/fmt clean.
- Gotcha: a container restart can wipe `~/.cargo`; reinstall with rustup.

## v1.2.0 release (2026-12-13)
- Tag `v1.2.0` at `1919950`; CI green (ubuntu/windows/macos, deny, fuzz,
  test); release workflow built 5 platforms and published **20 assets**
  (tar.gz/zip + `.sha256` each). Packaged `charcoal 1.2.0` smoke-tested:
  hello, async producer/consumer, cascade cancel, unobserved rejection CHC307.
- Windows CI failure was a test-only path assumption: the `file://` URL test
  expected `/`; build the expected path with `std::path::Path` so it matches
  native separators.
- `GITHUB_TOKEN` is valid; `OH_GIT_CREDENTIAL_ACCESS_TOKEN_GITHUB*` returned
  401, so the git credential helper must use `$GITHUB_TOKEN` explicitly.

## AI library + run-file fix (2026-12-13)
- `scripts/gen_packages.py` has `EXTRAS`/`PACKAGE_VERSIONS` and never
  overwrites the hand-written `ai_*` packages. `matrix_stats`,
  `matrix_transform`, `probability_{basic,dist,odds,sampling}` and
  `stats_{correlation,moving,outlier}` are 0.2.0 with purpose-specific
  functions (pearson/spearman, sma/ema, IQR outliers, trace/row_sums,
  rotation/translation, normal_cdf/binomial_pmf, sample/weighted_choice...).
- `charcoal run <file>` opens the enclosing project when the file is a bare
  relative name (`find_root` maps an empty parent to `.`), so `use` resolves;
  a file outside a project stays single-file.
- `docs/AI_GUIDE.md`, `examples/ml_linear.coal`, `examples/ml_knn.coal`; 278
  tests; bench ~1.0x. README/spec now say 130 natives, 53 conformance cases.

## Tooling fixes from a real app (2026-12-13)
- Parser hang root cause: the statement loops used `else if pos == before
  { advance }`, so after a diagnostic `synchronize()` could stop at `}`
  without consuming it -> infinite loop/OOM. Always advance when
  `pos == before`, even after `synchronize`.
- Keywords are valid member names after `.` (`Keyword::as_str`) and `at` is a
  function name, so `p.at()` works.
- `charcoal build` expands `use` via `Project::expand_source`;
  `Project::run_source_stdin` and the CLI project run use the stdin host, so
  `input`/`read_line()` work with `charcoal run [main.coal]`.
- `now_ms`/`now_s` return 0 on wasm32 (no panic); Node wasm check:
  `0\n0\nababab\n`. Rebuild `charcoal_wasm.wasm` after VM/std changes.
- `clamp_num` keeps ints; `*` repeats strings; `read_line()` native; 131
  natives, 1,035 package functions, 106 packages.
- Remaining app gaps: file I/O, argv, O(n) `push`, generic Arabic messages.

## v1.3.0 release (2026-12-13)
- Contextual `input`: a parameter name and an expression identifier; `input
  name` is still the statement. Fixes the OOM/confusing diagnostics from
  `func f input { ... }` seen in the showcase report.
- `pad_left`/`pad_right` optional fill via `Vm::register_native_range`
  (`Native { min_arity, max_arity }`).
- `words_of` splits camelCase (`snake("helloWorld") == "hello_world"`).
- WASM input queue: `charcoal_push_input(ptr, len)` + `CaptureHost` queue;
  Node test `read_line()` -> "Ali".
- `pkg install a b ...`; `pkg list` outside a project lists the catalog.
- 285 tests; acceptance; bench ~1.0x; tag `v1.3.0` at `70b2cc9`.
- Showcase (38 apps) issues traced to the v1.2.0 package; 1.3.0 includes the
  fixes. Remaining gaps: file I/O/argv, O(n) `push`, generic Arabic messages.

## v1.3.0 release verification (2026-12-13)
- Release workflow: 5 builds (linux x86_64/aarch64, windows x86_64, macos
  arm64/x86_64) + publish success; 20 assets.
- linux-x86_64 tar.gz sha256 OK; `charcoal version` -> 1.3.0.
- Packaged smoke test: `run main.coal` with `use`+`input`+`read_line` reads
  stdin; `check` and `build` expand `use`; built `.coalc` reads stdin;
  `func f input` -> `[1, 2, 3]`; `snake("helloWorld")`, `pad_left("x",3)`,
  `"ab"*3`; `pkg list` outside a project; `pkg install a b`.
- Remaining showcase gaps: file I/O/argv, O(n) `push`, generic Arabic.

## CI flake fixed after 1.3.0 (2026-12-13)
- The `charcoal-wasm` tests shared the global `INPUT` queue: a parallel
  `run_bytes` could drain `reads_queued_input`'s line -> `null`. Split into
  `run_bytes_with_input(bytes, VecDeque)` (explicit) and `run_bytes` (drains
  the global once). `v1.3.0` stays at `70b2cc9`; test fix `98e7dd6` on main.

## v1.4.0 canvas graphics (2026-12-13)
- `charcoal_vm::Canvas` (RGBA framebuffer) lives in the VM; 10 std natives:
  `canvas_new`, `canvas_width/height`, `canvas_clear`, `canvas_pixel`,
  `canvas_get`, `canvas_line`, `canvas_rect`, `canvas_fill_rect`,
  `canvas_circle`. Colors clamp 0-255; 4096/side and 64 MiB limits; one canvas.
- WASM exports `charcoal_canvas_ptr/len/width/height`; `run_bytes_full` returns
  `(text, Option<Canvas>)` and `run_bytes_with_input` stores it in `CANVAS`.
  The web template draws `ImageData` into `<canvas>` and hides text output.
- `examples/gui_mandelbrot.coal` (200x150, ~2.4s debug); `docs/CANVAS.md`.
- 287 tests; bench ~1.0x; tag `v1.4.0` at `6721e3c`.
- A native window host (egui/minifb) is still future work (v3 spec); the canvas
  API is host-agnostic and the web build is the GUI host.

## v2.0.0 curated catalog + fixes (2026-12-13)
- Catalog 106 -> 36: 67 generated clones plus empty `std` and `http` stub
  removed. Kept: first package per category, `EXTRAS` packages, 5 `ai_*`,
  `mathx`/`json`/`robotics`/`testkit`. `scripts/gen_packages.py` keeps index 0
  per group + EXTRAS + HAND_WRITTEN, deletes orphan `.coal` files; catalog.tsv
  has 36 rows / 353 functions.
- Fixes: `json` package uses native `json_escape`; `int(NaN/inf)` -> CHC302;
  `repeat` native + contextual `Keyword::Repeat` in `parse_primary`;
  `replace_literal`; `charcoal run --fuel/--heap` via `RunOptions`
  (`Vm::set_memory_limit`, not set_max_heap_bytes).
- 293 tests; bench ~1.0x; tag `v2.0.0` at `5e643a5`.
- Gotcha: bumping the workspace to 2.0.0 required internal path dep versions
  `^1.0.0` -> `2.0.0` in crates/*/Cargo.toml and fuzz/Cargo.toml.

## v2.1.0 host I/O + behavior + templates (2026-12-13)
- `Host` defaults: `read_file`/`write_file` (std::fs), `file_exists`, `env`
  (std::env), `args` (empty), `sleep_ms` (thread sleep; wasm no-op).
  `Vm::host()` accessor. WASM CaptureHost overrides file I/O with
  Err("file I/O is not available in the browser"); CHC311.
- std io natives: read_file, write_file, file_exists, env, args, sleep (149).
  `charcoal run <file> <args...>` -> RunOptions.args -> StdinHost.args -> args().
- `packages/behavior.tsv` (36 cases) + `catalog_packages_have_behavior_cases`.
- Templates: descriptions "قالب", `charcoal template` alias, `new --template`.
- 296 tests; bench ~1.0x; tag v2.1.0 at d4f1985.

## Web target (3.1.0, 2026-12-14)
- `charcoal build main.coal --emit web [--output DIR]` writes `index.html` +
  `charcoal.wasm` + `app.coalc` (default `dist/web`). Real DOM/CSS, no canvas.
- Shared crate `charcoal-web`: `WebMeta`, `WEB_TEMPLATE`, `web_index`,
  `WASM_RUNTIME`, `write_web`. CLI and IDE both use it; wasm asset lives at
  `crates/charcoal-web/assets/charcoal_wasm.wasm` (moved out of charcoal-ide).
- Natives: `web_render`, `web_title`, `web_css`, `web_route`,
  `web_storage_get/set`, `web_fetch`, `html_escape`. `Vm::call_named(name,args)`
  runs a function in the live VM; globals persist across calls.
- Events: `data-charcoal-on="click:fn"` (`submit`/`input`/`change`/`keydown`)
  call `charcoal_dispatch(name, payload)`; `__route__(path)` receives the hash
  path without `#`. JS strips `#` before dispatching.
- `web.toml` (project root): title/description/lang/dir/theme_color/background.
- Example: `examples/site/` (charcoal.toml + web.toml + main.coal).
- Release 3.1.0 verified end-to-end: the downloaded tarball builds the site.

## Gotchas (additions)
- wasm32 link needs `-C link-arg=--allow-undefined` in `.cargo/config.toml` for
  the `js_web_*` imports, plus `#[link(wasm_import_module = "env")]`.
- `charcoal.toml` is flat (`name`, `version`, `entry`) — not `[package]`.
- CharCoal functions: `func name p1 p2 { }` (no parentheses); calls use `()`.
- Assigning a name inside a function creates a local even if a global of the
  same name exists; reads see the global. Don't test mutation via functions.
- IDE tests need `ide/dist`: `npm --prefix ide ci && npm --prefix ide run build`.
- `charcoal-vm` now dev-depends on charcoal-runtime/charcoal-std (test cycle OK).

## Branding + ASCII + editors (2026-12-14)
- **User policy: never open PRs.** Merge/push directly to `main` (explicit
  request after PR #1 was closed). `main` holds the work (af179a8).
- Braille wordmark: `crates/charcoal-cli/assets/charcoal-logo.txt` (6x71
  `CHARCOAL`); copies in `ide/src/assets/`, `editors/vscode/`,
  `editors/vscode-oss/branding/`.
- TUI large header at >=90x32 (cap 40%), `:logo`, `:header`/F4; IDE
  `.welcome-ascii` + AboutModal; ASCII app `examples/ascii_logo` +
  `scripts/package-ascii-logo.sh`.
- VS Code extension is **esbuild-bundled** to `editors/vscode/dist/extension.js`
  (committed with `git add -f`; root `.gitignore` has `dist/`). Code-OSS
  rejects built-ins with production deps, so `dependencies` must stay empty.
- Code-OSS uses **pnpm** (packageManager) and Node 24.22.3 (`.nvmrc`); build:
  `apply-branding.sh`, `pnpm install`, `pnpm gulp compile`,
  `pnpm gulp vscode-linux-x64-min` (~8 min). Binary `bin/charcoal-oss`
  (v1.152.0). Verified in `/workspace/build`.
- VSIX installs into real VS Code (`code --install-extension`). Sandbox
  restarts wipe `/tmp`; keep big builds under `/workspace`.
- Code-OSS screenshot: `preview/code-oss-welcome.png`. Remove `extensions/copilot`
  (and filter `builtInExtensions`); do **not** delete `defaultChatAgent` (blanks
  the workbench). Title-bar glyph is still VS Code's codicon.
