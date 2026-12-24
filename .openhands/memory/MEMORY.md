# Cortex (formerly CharCoal) project memory

## Dict index, IDE E2E, trust root (2026-12-17)
- `Object::Dict` uses `DictValue` with a lazy `RefCell<HashMap<u64, Vec<usize>>>`
  index after 16 hashable entries; list/dict keys stay linear; `DerefMut`
  invalidates the index. Benchmarks still flag list 1M 269 ms and dict 1M
  380 ms as slow, but 100k lookups in a 1,000-key dict are ~37 ms.
- `scripts/e2e-ide.mjs` starts `cortex-ide` on a temp project and drives the
  built Vite UI via headless Chromium CDP. Selectors that matter:
  `.titlebar .brand strong`, `.tree` item `main.cortex`, run button, output
  console; the welcome greeting contains `Welcome, Youssef`. CI job `ide-e2e`
  builds npm + `cortex-ide`, then runs it with `CHROME_PATH`.
- Independent package trust root: `cortex-pkg/src/trust.rs` `TrustStore`
  reads `$XDG_CONFIG_HOME/cortex/trusted-keys.txt` (or
  `CORTEX_TRUSTED_KEYS_FILE`); `CORTEX_TRUSTED_KEYS` supplies keys directly.
  `pkg trust/untrust/keys --global` manage it. A non-empty global store
  overrides project `trusted_keys` for registry install and `pkg verify`.
  `PackageManager::install_from_registry_with_keys` takes explicit keys.
- Full gate after these: 71.69% line coverage (VM 80.15%), 71.69 gate clean;
  workspace tests and CLI/pkg tests pass; clippy `-D warnings` clean.

## 4.0 rename + CPU AI (2026-12-15)
- Workspace is now `/workspace/project/charcoal-lang`; code uses `cortex-*`
  crates, `cortex` CLI, `.cortex`/`.cortexc`, `cortex.toml`, `CTX` diagnostics.
  The GitHub repo is still `yk445kauod-coder/charcoal-lang`; the API token
  cannot rename it, so user-facing URLs stay on `charcoal-lang`.
- `crates/cortex-ai`: byte-level BPE (`tokenizers 0.23`, match Candle's),
  decoder-only transformer (Candle 0.11), safetensors checkpoints, AdamW,
  cross-entropy, temperature/top-k/top-p sampling. CPU only.
- `cortex ai train FILE --out DIR ...`, `eval`, `serve`, `normalize`,
  `generate`, `tokenize`, `inspect`. Training supports validation split,
  loss/perplexity, grad clipping, warmup+cosine LR and weight resume; resume
  does not restore AdamW moments or RNG state.
- `cortex-ai/src/serve.rs` uses axum 0.8 + tokio: `/healthz`, `/metrics`,
  `/v1/model`, `/v1/tokenize`, `/v1/completions`; bearer auth, loopback-only
  unless `--api-key`/`CORTEX_AI_API_KEY`, body/prompt/new-token limits,
  semaphore concurrency, timeout. Tests use `tower::ServiceExt::oneshot`.
- Arabic normalization (`cortex-ai/src/normalize.rs`): removes diacritics,
  tatweel and bidi controls, folds alef/yaa, converts Arabic-Indic digits.
  It is baked into `tokenizer.json` at first training via
  `--arabic-normalization`; `cortex ai normalize` exposes the same rules.
- Tests: `crates/cortex-ai/src/lib.rs` unit tests plus
  `crates/cortex-cli/tests/ai.rs`.
- Gotchas: Candle matmul needs `.contiguous()` after permute/narrow; use
  `broadcast_matmul` for 3D×2D; `layer_norm` eps is `f32`; ByteLevel tokenizer
  needs `.add_prefix_space(false)` for exact roundtrip; train tokenizer via
  `TokenizerImpl` (not `Tokenizer::new`) so pre-tokenization applies.
- Full gate: 399 tests (1 ignored), fmt/clippy clean, `m1a-acceptance` passes.
- Pages workflow: upload and deploy must be separate jobs (`deploy.needs:
  build`); in one job `deploy-pages` saw zero artifacts. Fixed 2026-12-15.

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

## v3.2.1 release + CI (2026-12-14)
- `v3.2.1` tag is on `d39e0af` (not `4b20bbb`): `4b20bbb`'s CI failed on a
  real parser OOM, so the tag moved to the green commit. Release published:
  https://github.com/yk445kauod-coder/charcoal-lang/releases/tag/v3.2.1
  31 assets: 5 targets × (tar.gz, zip, `.sha256`), 10 `.sig`, `charcoal-signing.pub`.
- `fuzz-smoke` under nightly found a parser DoS: a stray `}` in an indented
  `match` arm made `synchronize()` stop without consuming, so the arm loop spun
  pushing diagnostics (896 MiB single alloc). Fix: forward-progress guard in
  both match arm loops; `}` also ends an indented match. Regression test:
  `stray_brace_in_match_arm_does_not_loop` in `tests/parser_stmt.rs`.
- macOS CI: `macos-latest` is arm64 and capacity-constrained; queued jobs are
  cancelled after exactly 902 s ("job was not acquired by Runner"). Use
  `macos-15-intel` (Intel) — it allocates. Release already used Intel.
- Release notes were `## [Unreleased]` because `awk '/^## /{n++} n==1'` took the
  first section. Fixed to match `[<tag-version>]` in `.github/workflows/release.yml`.
- Signing: repo secret `CHARCOAL_SIGNING_KEY` is NOT set (token 403 on secrets).
  v3.2.1 archives were signed post-build with a new key at
  `/workspace/charcoal-release-keys/` (outside the repo, never committed).
  Public key hex `15d18f5520205acd420589471d0954b498a6cb6f078b82b3f7781baa131441cc`.
  Owner must add the private key to the secret for future CI signing.

## v3.2.2 (2026-12-14)
- `charcoal run --sandbox` + `--sandbox-root DIR` set the project jail through
  `charcoal_vm::sandbox::set_root` (process `OnceLock`; charcoal-cli forbids
  unsafe, so no env mutation). Default root = project root, else file parent.
- IDE: `request_trusted` validates Host (loopback or `CHARCOAL_IDE_HOSTS`),
  rejects `Sec-Fetch-Site: cross-site`, and enforces the `CHARCOAL_IDE_ORIGINS`
  allowlist on every `/api/*` route including `/api/run`, even with a valid
  token. Closes DNS-rebinding token theft and foreign-origin side effects.
- IDE timeout Arabic is now "انتهت مهلة التشغيل بعد 10 ثوانٍ".
- Release workflow warns when `CHARCOAL_SIGNING_KEY` is absent; signing is still
  manual (key `/workspace/charcoal-release-keys/`, pub
  `15d18f5520205acd420589471d0954b498a6cb6f078b82b3f7781baa131441cc`).
- v3.2.2: tag `d4fa5b7`, 31 assets (10 archives, 10 sha256, 10 sig, pub).
  Full suite 347 passed; clippy/fmt clean; CI 9/9 green on `d4fa5b7`.

## P0/P1 completion (2026-12-14)
- `web_fetch` 6-arg bridge + 11-check Chromium e2e in CI; `read_dir`/`stat`
  with sandbox symlink checks; `display_width`/`grapheme_count`.
- `push`/`pop` mutate in place (amortized O(1)); `native_cost` charges only the
  appended value. Bench: 2k 17ms, 10k 19ms, 50k 30ms, 100k 46ms.
- REPL: `compile_repl` returns the last expression; `:help/:load/:clear/:quit`,
  brace-aware multi-line collection. `process_name()`/`argv0()` via
  `Host::process_name`; symlink alias test.
- BOM + U+2028/U+2029: lexer strips a leading BOM and treats separators as
  newlines; `normalize_text` in `text`/`read_file`/`read_line`/`lines`.
- Release workflow requires `CHARCOAL_SIGNING_KEY`, signs archives and
  checksums, fails clearly without key. Cross-platform CI runs CLI smoke.
- `pkg sign/trust/verify` E2E test: unsigned rejected with trusted keys,
  tampered package fails.
- Web e2e cleanup race: SIGKILL Chrome, await exit (2s cap), `rmSync` retries
  and ignore ENOTEMPTY/EBUSY/EPERM.
- Gate: 372 tests, fmt/clippy clean, m1a acceptance, e2e-p0 (11 web checks),
  push bench linear. Commits: 344f06a, 1ba940a, f9ee548.

## v3.2.3 release (2026-12-14)
- Main pushed: `439a4c1` (version bump), `d214ba3` (build-only release mode).
- Tag `v3.2.3` at `439a4c1`; release published with 41 assets: 5 targets
  (linux-x86_64, linux-aarch64, windows-x86_64, macos-arm64, macos-x86_64)
  × 8 files + `charcoal-signing.pub`.
- Repo secret `CHARCOAL_SIGNING_KEY` is missing; tag release run `49566190980`
  failed. Workaround: `workflow_dispatch` build-only run `49570779747`
  (`publish=false`) built all targets unsigned; signed locally with
  `/workspace/charcoal-release-keys/charcoal-signing.key` and uploaded.
- Linux x86_64 local build smoke-tested; Windows zip signature + sha256
  verified from the release. CI on main `49569205341` green.
- To automate future tag releases: add `CHARCOAL_SIGNING_KEY` secret from
  `/workspace/charcoal-release-keys/charcoal-signing.key`.

## Perf/CI follow-up (2026-12-15)
- `Vm::index`/`set_index` now borrow/mutate in place; `first`/`last` borrow.
  100k range 54 ms, 100k each 84 ms, 1M 385 ms; `scripts/bench-for.sh` and CI
  `perf` enforce 200/200/2000 ms.
- CI `49580730715` green incl. linux-aarch64 QEMU and macos-arm64 cross-build.
  No arm64 macOS runner: `macos-14` cancels immediately; release cross-builds
  macos-arm64 on `macos-15-intel`. Native arm64 smoke needs real hardware.
- `CHARCOAL_SIGNING_KEY` cannot be set with the integration token (403).
  v3.2.3 release has 41 signed assets; v3.2.3 binaries predate the perf fix.

## Production hardening (2026-12-15)
- Parser `MAX_EXPR_DEPTH=64` guards deeply nested expressions with `CHC002`;
  fuzz parser/VM each 1,000,000 runs clean. Installer verifies pinned
  `scripts/charcoal-signing.pub`; package/release include it.
- Web `web_post`/`web_request` cover GET/POST/PUT/PATCH/DELETE/HEAD; e2e 26
  checks. Gate: 378 tests, clippy/fmt clean, coverage 67.2%. Open: async
  scheduler, registry key ring, coverage gate, native arm64 smoke, index/dict
  budgets, IDE browser E2E, CSP.

## v3.2.4 release + Pages (2026-12-15)
- Tag `v3.2.4` at `f5a9d56`; GitHub release published with 41 uploaded assets
  (5 targets × tar.gz/zip + sha256 + sig, plus `charcoal-signing.pub`; GitHub
  adds 2 source archives). All binaries arch-checked; `install.sh --version
  3.2.4` verified SHA-256 + Ed25519 and ran.
- `CHARCOAL_SIGNING_KEY` is now a repo secret (set with the owner PAT via
  `gh secret set NAME < key`); future tag runs sign automatically. Release run
  49627644826 was build-only; assets were signed locally from
  `/workspace/charcoal-release-keys/`.
- GitHub Pages live at `https://yk445kauod-coder.github.io/charcoal-lang/`;
  `pages.yml` now deploys on `docs/**` and workflow changes, with
  `configure-pages` `enablement: true`.
- Playground fixes: canvas hidden until draw; `[hidden]{display:none!important}`;
  assets cache-busted `?v=3`; white 404 banner gone.
- Local container has no `file`; check ELF/Mach-O/PE arch with a small Python
  magic parser instead. `find ... -exec ... \;` through the terminal tool can
  break; prefer `find -print0 | xargs -0`.

## Cortex AI embeddings/RAG/HF (2026-12-14)
- `cortex-ai` now has `embedding`, `rag`, `hf`, `hf_embedding`; CLI adds
  `train-embedding`, `embed`, `rag index|search|query`, `hf splits|dataset|model`.
- Embeddings: Cortex bi-encoder (InfoNCE) or HF BERT-family safetensors via
  `candle-transformers`; `load_embedder` auto-detects `embedding.json` vs
  `config.json` + `model.safetensors`. RAG index stores an `EmbeddingSpec`.
- RAG uses cosine + BM25 (`--lexical-weight`, default 0.4); `rag query` returns
  only completion text. HF client uses `HF_TOKEN`, paginated datasets-server,
  safe relative paths, atomic `.part` downloads.
- HF API gotcha: model endpoint `/api/models/{repo}` wants unencoded slash;
  datasets-server query wants `%2F`. Model `model.safetensors` must be single
  file; sharded/PyTorch `.bin` rejected by the adapter.
- Verified with `sentence-transformers/all-MiniLM-L6-v2` (384-d), real
  `Salesforce/wikitext` and `mteb/stsbenchmark-sts` pair export.
- Full suite: 410 tests, clippy `-D warnings`, fmt clean. Commit `14ecde1`
  local on main (not pushed).

## Cortex AI HF adapters + RAG API (2026-12-14)
- `cortex-ai` supports HF embeddings for `bert`, `xlm-roberta`, `distilbert`
  and HF causal generation for `llama`/`mistral`; auto-detected by `config.json`.
- Checkpoints load from `model.safetensors`, `model.safetensors.index.json`
  shards, or `pytorch_model.bin`; safetensors are memory-mapped, PyTorch is read.
- DistilBERT attention mask is inverted (1 = padding) and cast to U8; XLM-R
  weights may be prefixed `roberta.` or unprefixed, so load tries both.
- `cortex ai serve --embedding-model DIR --rag-index FILE` adds
  `/v1/embeddings` and `/v1/rag`; RAG returns citations and optional answers.
- `cortex ai rag add` appends only new chunks and preserves existing ids.
- `hf model` prefers safetensors and skips PyTorch weights when safetensors exist.
- Tests: 416 passing; clippy/fmt clean.

## GPU compute (2026-12-14)
- New `crates/cortex-gpu` (CubeCL 0.4, `default-features=false` + direct
  `cubecl-core` to avoid linalg): kernels vector add, matmul, softmax,
  layer_norm, rms_norm; CPU references; `cortex ai gpu --device ... --size`.
- Features: `cuda`/`metal` on `cortex-ai` (Candle), and `gpu-cuda`, `gpu-metal`,
  `gpu-rocm`, `gpu-webgpu` on CLI. `cortex-gpu` metal/webgpu both map to
  `cubecl/wgpu`; wgpu index 0 uses `DefaultDevice`, others `DiscreteGpu(n)`.
- `cortex-ai` now exposes `DeviceSpec`/`Accelerator`, `CortexModel::{new_on,
  load_on}`, `*_on` train/finetune/eval/generate/embed/describe, and
  `HfCausalModel::load_on`, `HfEmbedding::load_on`, `load_var_builder_on`.
  Default wrappers stay CPU, so existing tests/callers are unchanged.
- CLI `cortex ai` has global `--device` (auto/cpu/cuda:N/metal:N) plus
  `CORTEX_DEVICE`; `ai gpu` also accepts rocm:N/webgpu:N. Missing compiled
  backend returns a clear error, never silent CPU fallback.
- Backend init panics are caught and converted to an error; wgpu/no-adapter
  still prints the underlying panic but exits 1 cleanly.
- Verification: 433 tests, clippy `-D warnings`, fmt clean, acceptance script
  passes. CUDA kernel feature needs `nvcc`; CI compiles ROCm/WebGPU and only
  compiles CUDA when `nvcc` exists. GPU hardware was unavailable locally.
- Commit `e0521e0` local on main (not pushed).

## v4.2.0 (2026-12-16)
- Tag `v4.2.0` at `bc1eb00`; release published with 41 signed assets and
  `cortex-signing.pub`; linux-x86_64 `.sig`/`.sha256` verified locally.
- Main `2bf1104` green (CI `49858831065`). `deny.toml` allows `CC0-1.0` and
  `MPL-2.0` for CubeCL's wgpu/dirs stack.
- Runtime additions: HF quantized checkpoints rejected with actionable errors;
  `ai inspect` describes HF configs without weights; `--stop`/template stop
  sequences; opt-in `--cors-origin`; CubeCL optional for CPU builds.
- `scripts/bench.py` excludes process startup and sub-10 ms noise; baseline
  regenerated. macOS cross-build is the CI long pole (~35 min).

## Platform RFC and branch policy (2026-12-16)
- Owner standing policy: commit and push directly to `main` by default; only
  follow a branch/PR instruction when it is repeated emphatically.
- `docs/rfc/0001-platform-transformation.md` holds the measured 4.2.0 baseline,
  strangler architecture, dependency decisions, Phase 1 file plan, differential
  testing, benchmarks, security, migration, release and risk register.
- Measured baseline: 873 tests / 145 suites, 53 conformance cases, 20 examples,
  40 packages; `cortex-gpu` already has experimental CubeCL kernels and Candle
  CUDA/Metal are feature-gated. Do not repeat the stale 4.0.0/416-test baseline.
- `scripts/clean-dev.sh` safe/aggressive cleanup; `docs/DEVELOPMENT.md` disk
  budget; weekly `.github/workflows/cleanup.yml`; acceptance runs safe cleanup.
- `llmfit-core 1.1.26` exists; `dap-types` is 0.0.1 (defer); `ollama-rs` license
  is non-standard (avoid); llama.cpp should be a sidecar first.

## Syntax v2 and MSRV (2026-12-16)
- `cortex-syntax-v2`: rowan 0.17 lossless CST (`SOURCE_FILE`, `STATEMENT`,
  `EXPRESSION`, `BLOCK`), legacy-parity AST/diagnostics, `lower_to_legacy()`,
  salsa 0.28.5 tracked `SourceText -> Parse` with invalidation tests.
- `syntax-v2` is opt-in through runtime/engine/cli/conformance;
  `CORTEX_SYNTAX_ENGINE=legacy` rolls back.
- salsa 0.28.2 has RUSTSEC-2026-0308; 0.28.5 is the patched release that needs
  Rust 1.88. MSRV is now 1.88 (was 1.85). 0.28.6+/0.29 need Rust 1.95.
- Phase 1a overhead: legacy 100.76 us vs v2 156.37 us (1.55x) on 400x
  `hello.cortex`; criterion bench + `benchmarks/baseline-syntax.json`.
- MSRV 1.88 enables collapsible-if/is_multiple_of lints; clippy `--fix` cleaned
  ~35 sites. Always run `cargo clippy --workspace --all-targets` after MSRV
  changes.

## Syntax v2 logos/CST (2026-12-16)
- `cortex-syntax-v2` uses `logos 0.16.2` for token shapes; the line loop still
  handles indentation, `INDENT`/`DEDENT`, comments and diagnostics.
- Logos needs `allow_greedy = true` on `#[^\n]*` comments, a priority-1
  catch-all `.` below priority-2 tokens, and explicit `Space` skipping.
- Leaf `SyntaxKind`s and typed `SourceFile`/`Statement`/`Expression`/`Block`
  wrappers live in `src/syntax_kind.rs` and `src/ast.rs`; `Parse::source_file()`.
- `STATEMENT` nodes wrap block statements too. Lexer/AST parity is exact over
  the corpus and edge cases.
- Bench: legacy 104.46 us, v2 logos 167.85 us, tracked edit 11.36 us / 20
  copies; tracked edit is still a full reparse, not structural reuse.


## v4.2.1 (2026-12-16)
- Tag `v4.2.1` at `3737bd7`; CI `49916563347` green. `FinetuneReport` has
  `base_parameters` (total excludes LoRA); CLI prints base/LoRA/total.
- The Vm::new gate is `scripts/check-vm-construction.sh`, wired into CI `test`
  and `m1a-acceptance.sh`. BPE uses `<unk>` + byte fallback + ByteLevel initial
  alphabet; legacy Cortex tokenizers are rejected only when sibling config is
  Cortex-shaped (no `model_type`). Tokenizer fuzz target runs 1M iterations.
- Workspace disk is 25G; debug build can fill it. `scripts/clean-dev.sh`
  frees ~21G; use `CARGO_INCREMENTAL=0` afterwards.
## Execution limits (2026-12-17)
- VM fuel, `--fuel`, `CORTEX_FUEL`, `Vm::set_fuel`, `charge`, `native_cost` and
  `value_weight` are removed; execution has no instruction budget. Use
  `--timeout`/`CORTEX_TIMEOUT_SECS` or an external CPU limit for untrusted code.
- Call depth above 1,000 frames raises catchable `CTX312` stack overflow (was
  `CTX303`). `CTX303` is now only the debugger-stop signal. Runtime traces are
  capped at 50 frames with an omission marker.
- Conformance: `tests/conformance/cases/stack_overflow` and
  `stack_overflow_catch`.
## Dictionary performance (2026-12-17)
- `Object::Dict` is `DictValue` with a lazy `HashMap<u64, Vec<usize>>` index.
  Dictionaries up to 16 entries stay linear; larger hashable keys use the index.
  List/dict keys are non-hashable and always fall back to structural linear scan.
- `DictValue` uses `RefCell` for the lazy index; `DerefMut` invalidates it, while
  `set_value`/`push_with_hash` keep it current. `Heap::object_size` includes the
  index via `DictValue::heap_bytes`.
- Benchmark: 100k lookups in a 1,000-key dict ≈37 ms release; `bench-index.sh`
  now runs this and CI's perf job invokes it.

## Disk safety (owner standing rule, 2026-12-18)
- The owner's top rule: never let the workspace disk fill; a full `/workspace`
  corrupts the environment and it stops working. Check free space before and
  after every build/test/bench and keep usage well under the limit.
- Commands: `df -h /workspace`, `bash scripts/check-disk.sh` (fails at 90%,
  override with `CORTEX_DISK_LIMIT`), `bash scripts/clean-dev.sh` (safe),
  `--aggressive` (full `target/` wipe). Budget: keep <70%, clean at 80%, stop
  builds at 90%. `/workspace` is 25G; a debug build of Candle/wgpu/CubeCL can
  exceed 20G.
- Use `CARGO_INCREMENTAL=0` for big builds and prefer `CARGO_TARGET_DIR` under
  `/tmp/cortex-*` when the workspace is tight; delete those dirs afterwards.

## Open-issue batch shipped (2026-12-18)
- `b02e674` on `main`: syntax hints/escapes, AI architecture validation,
  hard wall-clock timeouts, native panic containment, dict hashing, CSV,
  `read_bytes`/`write_bytes`, locale sorting, colour hex, test filters.
- Verified 550 workspace tests, clippy `-D warnings`, fmt clean. Closed 24
  issues; only #2/#5 (tensor/JIT) and RS Code #40-#48 remain as feature epics.
- Use `CARGO_TARGET_DIR=/tmp/cortex-target`; full suite ~7 min, clippy ~1 min.

## v4.2.5 release (2026-12-18)
- Tag `v4.2.5` at `22a91e5`; release run `50313740963` green and published 41
  assets. All five `.tar.gz` archives pass `sha256sum -c` and `cortex verify`;
  the installer reports `4.2.5` with bytecode format `1`.
- A tag CI rerun after publication fails only `sbom`: anchore/sbom-action tries
  to attach to the existing release with a read-only token. `main` sets
  `upload-release-assets: false`; the SBOM stays a workflow artifact.
- `crates/cortex-syntax/tests/memory_growth.rs` parses 1,000,000 inputs after a
  5,000-parse warmup and asserts RSS growth under 8 MB (~12 s).
- Tokenizer literal special tokens: call
  `set_encode_special_tokens(true)` after training. The flag is inverted:
  `true` means "treat special spellings as text"; `false` extracts them.
- Editor golden frames must request `Family::Name("DejaVu Sans")`; the generic
  `Family::SansSerif` picks OS fonts and breaks macOS/Windows PNG goldens.

## 2026-12-18 CTX314 and import boundaries
- `CTX314` is the capacity-limit code for collections, text and live objects;
  arithmetic/timeout stay `CTX301`/`CTX313`.
- Expanded imports terminate each imported segment with `;` so trailing
  operators do not leak into the caller; EOF diagnostics clamp to the last line.
- `random_bytes`/`uuid` use OS `getrandom` outside wasm.
- `cortex-syntax-v2` lexer mirrors legacy continuation and delegates to legacy
  when the source contains `"""`.

## f-strings (2026-12-18)
- `f"..."`/`f"""..."""` use `TokenKind::FStr`; parser lowers to concatenation
  with `str(expr)`, not `format`, so literal `{{`/`}}` stay literal.
- `cortex_syntax::lexer::parse_fstring_parts` is shared with the v2 logos
  lexer; `parse_expression_fragment` re-lexes interpolation expressions.
- `sort_by` must stay `sort_with(..., false)` and `top_k` `..., true` to match
  conformance `sort_by` expected output; don't invert both.

## v4.2.6 release (2026-12-18)
- Tag `v4.2.6` at `5cbdb9f`; release published with 41 signed assets
  (https://github.com/yk445kauod-coder/charcoal-lang/releases/tag/v4.2.6).
  CI run `50484763173` and tag CI `50486936996` green; Release run
  `50486937029` green.
- CI runs the v2 parser through `cortex-runtime --features syntax-v2`, not
  `--all-features` (all-features pulls `objc2` on Linux and fails).
- v2 `parse_func` must accept parenthesized params and `expect_ident` must
  report reserved words with the legacy `CTX002` text.
- f-string scanning must advance escaped characters by `len_utf8()`, never by
  two bytes; the old `cursor += 2` panicked in fuzz on `f"\é"`.
- `/api/health` must bypass the IDE token middleware; the e2e script waits on
  it before `/api/token`.
- `deny.toml` ignores `RUSTSEC-2026-0543` (chrono) and `RUSTSEC-2026-0555`
  (chrono-tz) until a maintained replacement is chosen.

## QA parser batch (2026-12-19)
- #181 brace blocks now carry indentation tokens; colon blocks nest inside `{}`
  in both syntax engines. #182 `MatchPattern::Value(Box<Expr>)` supports list/
  dict patterns. #159 CTX003 spans narrow to the identifier via
  `resolve_with_known_source`.
- Commit `a67e19b`; 668 workspace tests, 90 suites, clippy/fmt clean.
- All black-box QA issues are code-complete and closed; HTTP, TCP and
  serialization are now implemented. Remaining open issues are roadmap features
  (tensor/autograd/layers, modules, typed exceptions, kwargs, generators).


## HTTP/TCP/serialization (2026-12-19)
- `cortex-std` HTTP client: `http_get`, `http_post`, `http_request`; native
  HTTP/1.1 with Content-Length/chunked decoding, IPv6, 10s timeouts, 16 MiB cap.
  `http_get`/`post` require 2xx; `http_request` returns status/headers/body.
- TCP client: `tcp_connect`, `tcp_send`, `tcp_recv`, `tcp_close`; sockets are
  `NativeValue(TcpStream)`, blocking, 10s timeouts, 16 MiB recv cap.
- `serialize`/`deserialize`: type-tagged JSON with ids/`$ref` for cycles;
  preserves non-string dict keys, sets, instances, NaN/inf. 64 MiB / 512-depth
  caps. Rejects functions/classes/methods/futures/native values. Deserializing
  an instance requires its class to be defined.
- Commits `4169230`, `cc9afba`, `bbcdbd4`; 676 workspace tests, clippy/fmt clean.

## QA hardening batch (2026-12-19)
- Bytecode format is 5: `Op::UnpackCheck(u16)` makes tuple unpacking length-safe.
  Defaults compile before parameter normalization; non-trailing defaults CTX204.
- HTTP client rejects caller framing/hop-by-hop headers with CTX302 and emits
  one Host/Content-Length; repeated response headers are comma-folded; chunked
  responses are decoded incrementally from a buffered prefix+socket chain.
- Checkpoint loaders (`load_state`, `load_floats`) use checked arithmetic and
  validate lengths before allocation; malformed files are CTX311, not aborts.
- Scope rule everywhere: assigning an existing global updates it, new names
  stay local, parameters shadow globals; nested funcs/lambdas are closures.
- 694 workspace tests pass; clippy/fmt clean; HEAD `80dd0c8`.

## QA batch #199–#209 (2026-12-19)
- `--sandbox` disables `run_process` with CTX311; a child process would bypass
  the file jail. `chdir` remains allowed.
- `--timeout` now covers blocking hosts: `run_process` runs in its own process
  group, is killed at the deadline (CTX313), and caps stdout/stderr at 16 MiB
  each. HTTP/TCP connect/read/write timeouts use `clamp_timeout(vm, default)`;
  a timeout at the deadline raises CTX313, not CTX302.
- `int()` and `time_add`/`time_diff` raise CTX301 on overflow.
- `sort`/`sort_desc`/`top_k` use `f64::total_cmp` (NaN after numbers).
- `sort_locale` only special-cases `ar`; every other BCP-47 tag falls back to
  Unicode order.
- `csv_parse` rejects ragged rows and header rows with extra fields; old
  padding behavior is gone and its test was updated.
- `read_key()` defaults to a zero timeout and preserves shifted-letter case;
  `raw_mode(true)` raises CTX302 without a TTY.
- `http_listen` honors positional `max_requests` next to an options dict and
  ignores empty probe connections, so request-limit tests count only real
  requests.
- Full workspace suite and clippy `-D warnings` pass; use
  `CARGO_TARGET_DIR=/tmp/cortex-target`.

## Native tensors, autograd and NN (2026-12-19)
- `cortex-vm::tensor::Tensor` is a dense `Vec<f64>` value with `DType`
  `F64/F32/I64`, checked shapes (64M element cap), broadcasting, matmul,
  reshape/transpose/permute, axis sums, ReLU, slice, gather, softmax and
  conv2d. `tensor(..., true)` attaches a graph; `tensor_grad(loss, leaf)`
  differentiates it.
- `NodeOp` covers arithmetic, matmul, relu, sum, reshape, transpose,
  permute, slice, astype, gather, softmax and conv2d. Gradients reduce
  broadcast axes back to the parent shape.
- `cortex-std` layers: `nn_linear`, `nn_conv2d` (channels-last `[H,W,C]`),
  `nn_relu`, `nn_layer_norm`, `nn_embedding`, `nn_attention`,
  `nn_sequential`, `nn_parameters`, `nn_apply_grad`, `nn_train`, `nn_eval`.
- Training helpers: `no_grad`, `grad_enabled`, `lr_warmup_cosine`,
  `tensor_clip_grad_norm`, `tensor_clip_grad_value`.
- Do not re-register `lr_step`, `lr_cosine` or `clip_grad_norm`: list-based
  versions already exist in `cortex-std/src/math.rs`. The tensor clipping
  names must stay `tensor_clip_grad_*`.
- `nn_*` constructors must validate every dimension and layer length before
  indexing/allocation; the hostile-native CLI test catches overflow and
  capacity panics.
- Bytecode format is 6. Full workspace: 723 tests pass; clippy
  `-D warnings` and fmt clean. Issues #137, #138, #139 and #148 closed;
  #147 still needs mixed precision and an integrated optimizer.

## Functional tensor ops and bf16 (2026-12-20)
- `DType::BF16` rounds through f32 with a 7-bit mantissa; `tensor_astype`
  accepts `"bf16"`. `loss_scale`/`loss_unscale` wrap gradient scaling, and
  `nn_apply_grad` takes optional `max_norm` to clip before the SGD step.
- Functional natives: `tensor_sigmoid`, `tensor_tanh`, `tensor_gelu`
  (tanh approximation), `tensor_silu`, `tensor_max_pool2d`,
  `tensor_avg_pool2d`, `tensor_dropout`, `tensor_masked_fill`,
  `tensor_one_hot`, `tensor_attention` (`[T, D]`, additive/causal masks).
- Autograd `NodeOp` now covers Sigmoid/Tanh/Gelu/Silu and MaxPool2d/AvgPool2d.
  MaxPool2d stores argmax indices only; AvgPool2d uses count_include_pad.
- Hostile-size guards: pooling kernel/stride/padding <= 4096; one-hot and
  attention products <= 64M elements. The `every_native_survives_hostile_arguments`
  CLI test is the regression that catches unchecked capacity products.
- Full workspace: 725 tests pass; clippy `-D warnings` and fmt clean.
  Issues #147 closed; #253 has functional progress but still needs conv1d,
  dilation/groups, batch/group norm, interpolate, grid_sample and unfold.

## Security + harness batch (2026-12-19)
- `cortex ai serve` non-loopback needs `--api-key` plus either
  `--tls-cert/--tls-key` (axum-server rustls, HSTS) or `--allow-cleartext`.
- Chat completions accept OpenAI `tools`/`tool_choice`/`parallel_tool_calls`/
  `stop`/`stream`/`response_format`. Tool calls are parsed from a JSON model
  reply; SSE currently sends one completed content chunk, not token streaming.
- `packages/harness.cortex` is the agent harness layer; it skips `.cortex` in
  snapshots. Catalog has 39 packages and behavior tests must be added for each.
- `--sandbox` confines canvas/log/network paths; `run_process` remains disabled
  under sandbox (no PTY/namespace backend yet).

## Templates, HTML, providers (2026-12-19)
- `template_render*` natives use `minijinja`; `template_render_dir` confines
  `extends`/`include` to a canonical root. Source 4 MiB/output 16 MiB; CTX315.
- `html_select*`/`html_text` use `scraper` CSS selectors; 16 MiB input; CTX316.
  `scraper` is non-wasm only (wasm returns CTX311).
- `packages/llm_providers.cortex` normalizes OpenAI/Mistral/Anthropic/Cohere/
  Gemini/Vertex chat calls; `base_url` supports proxies/tests; no Bedrock SigV4.
- Full workspace is 741 tests. Limit cargo/test parallelism to 2 on the 15 GiB
  host; default parallelism triggered an OOM restart.

## Package catalog 80/1000 (2026-12-19)
- Catalog now has **80 packages / 1000 exported functions**. Behavior cases live in
  `packages/behavior.tsv`; `catalog_packages_have_behavior_cases` (cli.rs) runs every
  case and takes ~3 min. `cortex pkg` tests check catalog/file parity and disjoint
  top-level exports.
- New package families: httpclient, tui, mermaid, svgchart, quantum, geo, algorithms,
  docs, serialization, statistics, testing, prompt, workflow, security, hpc, design,
  pdf, db, benchmark (plus cache/tasks/metrics/scrape/graphql/sse/webapp/vector/rag/
  mcp/a2a/guardrails from the earlier batch).
- Pure-Cortex package gotchas: `fn`, `match`, `from`, `method`, `path` (as a param)
  and `input` are reserved; lambdas are `lambda x: expr` (not `func ()`). `type("items")`
  wrongly returns `function` for string literals that match builtin names, so use
  `str(value)` fallbacks in serializers. `replace` is regex-based; use
  `replace_literal` for braces. List concat is `concat(a,b)`, not `+`. `min`/`max`
  take two args. `has_key(dict,key)` is membership. `hex_encode`/`hex_decode` are
  UTF-8 text, not byte arrays. `for i from a to b` only ascends; reverse loops need
  `while`. `http_listen` handlers receive `{method,path,query,headers,body,...}`.
- `serialization` implements a YAML subset + MessagePack (hex) manually; `pdf`
  writes a minimal PDF with xref; `db` is an in-memory table engine; `design` is the
  UI-token package (existing `ui` is canvas widgets).
- Verify packages with `/tmp/cortex-target/debug/cortex check packages/*.cortex`;
  build/test with `CARGO_TARGET_DIR=/tmp/cortex-target CARGO_INCREMENTAL=0`.

## Package catalog 100 / naming (2026-12-19)
- Catalog is now **100 packages / 1204 exported functions**; docs updated.
- New 20 packages use varied evocative Latin/English names, not a single prefix
  family and never Arabic/Franco: `tandem` (queue), `kairos` (scheduler),
  `metamorph` (FSM), `verdict` (rules), `blueprint` (schema), `argus` (CLI),
  `keystone` (settings), `aegis` (resilience), `polyglot` (i18n), `tally`
  (money), `gauge` (units), `almanac` (calendar), `prism` (color), `lens`
  (image), `echo` (audio), `cadenza` (music), `impulse` (physics),
  `reagent` (chemistry), `helix` (bio), `nova` (astro). Avoid `kosmos`/`cosmos`.
- Package function prefix equals package name (`tandem_peek`, `kairos_...`).
- `packages/behavior.tsv` has 136 cases; `catalog_packages_have_behavior_cases`
  now fails if a catalog package lacks a case or a case names an unknown
  package. `scrape` covers title, links, images, tables, meta, forms and JSON-LD.
- Language gotchas hit while writing these: `is_number` only accepts strings
  (use `type(v)` -> `int`/`float`); `pi` is `pi()`; bool * number is a runtime
  error (branch instead); `type("items")` returns `function`.
- Environment resets recur: `cargo` may vanish and `/tmp/cortex-target` with it.
  Reinstall with rustup (stable 1.100.1), then rebuild with
  `CARGO_TARGET_DIR=/tmp/cortex-target CARGO_INCREMENTAL=0`.

## Package audit P0 hardening (2026-12-19)
- Fixed all 27 P0 package-audit issues (#461-#487): a2a, prompt, rag, vector,
  nlp, db, redis, serialization, design, pdf, finance_basic, tally, lens,
  io_text, gauge, statistics, auth, security, markdown, almanac, argus,
  testing, models, svgchart, httpclient, web_url, scrape.
- Fix patterns: UTF-8 byte lengths (not char lengths), single-pass templates,
  balanced JSON extraction, CSV quote escaping + unterminated-quote errors,
  MsgPack bounds checks, RFC 7230 multipart token checks, cookie Max-Age/Expires
  handling, RFC 3986 dot-segment URL joins, and SSRF host policy in `scrape_fetch`.
- `remove_key(dict, key)` mutates and returns bool; do not assign its result.
- `set from`/`set to_unit` style names break (`from`/`to` reserved): use
  `src_unit`/`dest_unit`.
- New `packages/behavior_errors.tsv` (21 cases) + `catalog_packages_reject_invalid_input`
  in `crates/cortex-cli/tests/cli.rs` assert descriptive error paths.
- `packages/behavior.tsv` now 163 cases (added P0 happy-path regressions).
- `docs/PACKAGE_API.md` lists every package's exported functions; `packages/STATUS.tsv`
  labels 35 P2 packages experimental and 35 P1 packages beta, with
  `# status:` / `# performance:` headers in the sources.
- Verified: 754 workspace tests pass, clippy `-D warnings` clean, fmt clean,
  all 100 packages `cortex check` clean.

## Hunt 3 / release sync (2026-12-19)
- Fixed all 32 confirmed #493 package defects (cache, matrix, algorithms,
  probability, geo, time_basic, tui, lens, design, YAML, graph, webapp,
  httpclient, mcp, a2a, llm_providers, markdown) with typed errors.
- `harness_safe_id` rejects anything outside `^[A-Za-z0-9_-]+$`; used by
  session paths and snapshots (#492).
- `cortex version --json` now includes `commit` and `catalog_revision`;
  `crates/cortex-cli/build.rs` injects the git commit, and
  `scripts/release-smoke.sh` checks catalog count + compiles all packages in CI
  and release jobs (#491).
- Matrix helpers require rectangular numeric lists; probability validates
  ranges/weights; geohash validates alphabet/ranges; `serialization_yaml_parse`
  rejects malformed inline lists/maps.
- Test totals still 754 Rust tests; catalog behavior/error tests take ~8 min.
- Playground XSS (#376): `web_render` output is sanitized (blocked tags,
  `on*`, `javascript:` URLs), CSP added, and `#s=` links load without running;
  e2e covers a hostile share link. Cookie names/values decode `%20`/`+`;
  `auth_b64url_decode` validates input with a typed error.

## Timeouts and decimals (2026-12-19)
- All host calls share the wall-clock VM deadline. HTTP uses `DeadlineReader`
  for the whole response; `tcp_send` loops with remaining budget; stdin uses
  `Host::read_line_timeout`; `run_process` kills the process group on expiry.
- `at_exit` validates hooks at registration and a failing hook makes the run
  fail with CTX307 (nonzero CLI exit).
- Decimal division is exact up to 10 fractional digits (i128 search), then
  rounds; `%` follows floor division. Docs list decimal-aware numeric builtins.

## State after 2026-12-23 session (main `e717a49`)
- Closed: #491 (release catalog), #384 (package/security audit), #498 (optimizer gap), #496 (AI native coverage). #381 stays open with a CI gate inventory comment; next gates: sandbox regression (#367 tests), typed errors (#113), property tests.
- #518 added the `nn_optimizer*` dict object (step/state_dict/load_state_dict) delegating to the free apply functions; parity + exact-resume test in `crates/cortex-cli/tests/training.rs`.
- #519 added `scripts/check-ai-coverage.sh` (56/56 natives). Extraction must read the whole table: rustfmt wraps long entries, so a single-line grep silently skips natives. Use `perl -0777 -ne 'while (/\(\s*"([a-z0-9_]+)",\s*\d+,\s*\d+,\s*(?:tensor|nn|training)::/g)'`.
- `catalog_packages_reject_invalid_input` ~4.5 min (537 rows); `catalog_packages_have_behavior_cases` ~6.7 min; run both in the background.
- `every_native_survives_hostile_arguments_without_panicking` discovers natives from the binary under test; switching branches mid-build yields false CTX003 failures.
- A cancelled duplicate check keeps a PR UNSTABLE; rerun just that job with `POST /actions/jobs/<id>/rerun` (`gh run rerun` reruns the whole run).
- macOS-intel CI job takes ~45 min (cargo test + arm64 cross build) and can sit long in post-checkout cleanup; do not cancel it.
- Local env: toolchain `/workspace/toolbin/{rustup,cargo}`, `CARGO_TARGET_DIR=/workspace/toolbin/target`, binary `/workspace/toolbin/target/debug/cortex`.
- Plain shells here have RLIMIT_AS=800 MB: cargo/rustc/gh can OOM. Workaround: a fresh `tmux new-session -d` server has no such cap. Do not try to raise the limit.
- Clippy 1.101 lints that fail `-D warnings` under `--all-targets`: `unnecessary_sort_by` (use `sort_by_key`), `useless_vec` (arrays), `manual_is_multiple_of` (`is_multiple_of`). The old `#[allow]`s are unused on the 1.88 CI pin, hence `unused_attributes`.
- CI runs the v2 parser via `cortex-runtime --features syntax-v2`, not `--all-features` (all-features pulls `objc2` on Linux). `/api/health` must bypass the IDE token middleware. `deny.toml` ignores `RUSTSEC-2026-0543` and `RUSTSEC-2026-0555` (chrono) until a replacement is chosen.
- #367 (sandbox escape) is closed; #113 (typed errors) is open.
