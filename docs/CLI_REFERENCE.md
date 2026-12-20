# Cortex CLI reference

`cortex` runs, checks and builds Cortex programs and projects. Run
`cortex --help` or `cortex <command> --help` for the exact option list.

## Global behavior

- With no command, `cortex` opens the terminal UI (same as `cortex repl`).
- `cortex run`, `check`, `build` and `test` accept a file, a project
  directory, or nothing.
- With no path, the CLI searches upward for `cortex.toml`; without one it
  uses `main.cortex` in the current directory.
- User errors exit with `1`. A missing launcher or another tool failure exits
  with `2`.

## `cortex run [FILE] [--json] [--heap BYTES] [--timeout SECS | --no-timeout] [--stack FRAMES] [--sandbox] [--sandbox-root DIR] [--stats] [ARGS...]`

Runs a `.cortex` source file or a compiled `.cortexc` module.

- A file inside a project resolves `use` imports against that project.
- A standalone `.cortex` file runs without a project; leading `use` imports are
  resolved next to the file, then in `packages/`, `plugins/` and `src/`.
- A directory uses its manifest entry.
- `--json` prints diagnostics as JSON.
- `--heap BYTES` sets the heap limit (default 67108864); `kb`/`mb`/`gb` suffixes are accepted, so `--heap 512mb` works.
- `--timeout SECS` sets the wall-clock limit (default 30 seconds). `--timeout 0`
  or `--no-timeout` disables it. The limit raises `CTX313` and a non-zero exit
  status. It is checked around every host call: `sleep` is clamped to the
  remaining budget, `run_process` is killed at the deadline, and HTTP/TCP
  connect, read and write timeouts are clamped to the remaining budget. The
  `CTX313` message names the active limit and suggests `--timeout SECS` or
  `--no-timeout`.
- The 30 s default applies to batch programs. `http_listen` servers and
  `cortex run --window` clear the default and run until stopped; an explicit
  `--timeout` still stops them at the deadline.
- `--stack FRAMES` raises the maximum call depth (default 1000, must be at
  least 1). Exceeding it raises `CTX312`; `recursion_limit(n)` changes the
  limit from inside a program.
- `--sandbox` confines file access (`read_file`, `write_file`, `append_file`,
  `file_exists`, `read_dir`, `stat`) to the project directory; absolute paths
  and `..` escapes are rejected. `run_process` is disabled with `CTX311`
  because a child process would bypass the jail. The sandbox does not restrict
  `env()` or network-capable hosts; use an OS container or VM for untrusted
  code.
- `--sandbox-root DIR` sets an explicit sandbox root (implies `--sandbox`).
- `--stats` prints wall-clock time to stderr after a successful run.
- Program output streams to stdout as it is produced unless `--json` or
  `--window` is set.
- Arguments after the file are exposed to the program as `args()`. Flags after
  the file (for example `cortex run app.cortex --verbose`) are forwarded
  without requiring `--`.

```bash
cortex run
cortex run main.cortex
cortex run my-project
cortex run build/app.cortexc
cortex run app.cortex alpha beta
cortex run app.cortex --verbose
cortex run --sandbox app.cortex
cortex run --sandbox-root /srv/app app.cortex
```

## `cortex check [FILE] [--json]`

Lexes, parses, resolves and verifies without executing. Returns `1` when any
diagnostic is produced.

```bash
cortex check main.cortex
cortex check . --json
```

`check` accepts `.cortex` sources only. With `--json`, every diagnostic carries
a non-null `line`; project diagnostics also include `column` and the source file
name in the surrounding report.

## `cortex build [SOURCE] [-o OUTPUT] [--emit exe|bytecode]`

Compiles a source file into either:

- `exe` (default): a standalone launcher with the bytecode appended. The
  launcher is the `cortex` binary next to the running executable.
- `bytecode`: a portable `.cortexc` module.

Defaults are `SOURCE` without its extension for executables and
`SOURCE.cortexc` for bytecode. The build refuses to overwrite the source file.
`--emit bytecode` is the documented spelling; `--bytecode` remains as a hidden
compatibility flag.

```bash
cortex build main.cortex
cortex build main.cortex -o build/app
cortex build main.cortex --emit bytecode
```

## `cortex debug [FILE] [--break LINE]...`

Runs a program under the breakpoint debugger. See [DEBUGGER.md](DEBUGGER.md)
for commands and limitations.

```bash
cortex debug main.cortex
cortex debug --break 12 --break 20 main.cortex
```

## `cortex fmt [PATH] [--check] [--indent[=N]]`

Formats `.cortex` files by normalizing line endings, trailing whitespace and the
final newline. `--check` writes nothing and exits `1` if any file would change.
`--indent` also re-indents by brace depth with two spaces per level; `--indent=N`
picks another width. Braces inside strings and comments are ignored, and a file
that does not parse is left untouched. See [FORMATTER.md](FORMATTER.md) for the
exact rules and skipped directories.

```bash
cortex fmt main.cortex
cortex fmt --check .
cortex fmt --indent .
cortex fmt --indent=4 --check .
```

## `cortex lint [PATH] [--json] [--fix]`

Runs the compiler front end and style checks. Reports `file:line:column: code
message` or a JSON array. Exits `1` when issues remain. `--fix` applies the
same whitespace-only normalization as `cortex fmt`, then reports remaining
issues.

```bash
cortex lint .
cortex lint --json main.cortex
cortex lint --fix .
```

## `cortex lsp`

Runs the language server on stdin/stdout. See [LSP.md](LSP.md) for editor
configuration, capabilities and limitations.

```bash
cortex lsp
```

The standalone `cortex-lsp` binary behaves identically.

## `cortex keygen [--out DIR] [--force]`

Creates `cortex-signing.key` (PKCS#8 Ed25519 private key, hex) and
`cortex-signing.pub` (raw public key, hex). The private key is written with
mode `0600` on Unix. The command refuses to overwrite an existing pair unless
`--force` is passed. Only the public key is printed.

```bash
cortex keygen --out .keys
```

## `cortex sign FILE [--key FILE] [--output FILE]`

Signs the exact bytes of `FILE` and writes a JSON signature (default
`FILE.sig`) containing the algorithm, public key, signature and BLAKE3 checksum.
The default private key is `cortex-signing.key`.

```bash
cortex sign dist/cortex-<version>-linux-x86_64.tar.gz --key .keys/cortex-signing.key
```

## `cortex verify FILE [--signature FILE] [--public-key FILE]`

Verifies the Ed25519 signature and recomputes the BLAKE3 checksum. Pass
`--public-key` to pin the trusted key; without it, the public key embedded in
the signature file is used, which only proves the signature is self-consistent.

```bash
cortex verify dist/cortex-<version>-linux-x86_64.tar.gz \
  --signature dist/cortex-<version>-linux-x86_64.tar.gz.sig \
  --public-key .keys/cortex-signing.pub
```

## `cortex version [--json]`

Prints the CLI version and the bytecode format version.

```bash
cortex version
cortex version --json
```

`--json` is intended for installers and upgrade checks:

```json
{"name":"cortex","version":"1.0.0","bytecode_format":6}
```

## `cortex new NAME [--framework NAME] [--template NAME]`

Creates a project directory containing `cortex.toml`, `main.cortex` and, for
non-blank frameworks, package dependencies and starter code. The directory
must not already exist.

Frameworks: `blank`, `cli`, `web`, `ai`, `robotics`, `game`.

```bash
cortex new hello
cortex new api --framework web
```

## `cortex test [PATH] [--filter TEXT] [--json] [--fail-fast] [--list] [--timing] [--allow-empty] [--test-timeout SECS] [--watch]`

Runs every `.cortex` file under `tests/` as an independent program. A file may
instead declare named blocks:

```cortex
test "adds one" {
  assert_eq(1 + 1, 2)
}
```

Each block runs in its own VM after the file's top-level setup, so state does
not leak between tests. Blocks are reported as `tests/file.cortex::name`,
`--filter` matches either the path or the block name, and `--list` prints every
block. `fake_now(millis)` makes `now_ms`/`now_s` deterministic inside a test;
`fake_now(null)` restores the system clock. Symlinked test files are skipped.
Each file is reported as `ok` or `FAILED`; the command returns `1` if any test
fails. `--filter` keeps paths containing `TEXT` and
fails when nothing matches, `--fail-fast` stops at the first failure, and
`--list` prints discovered tests without running them. `--timing` adds the
duration of each test and a slowest-first summary. An empty run fails unless
`--allow-empty` is given. `--test-timeout SECS` bounds each test (default 30,
`0` disables) and reports a timed-out file as `FAILED` instead of hanging the
suite. `--watch` re-runs the suite whenever a `.cortex` file under the target
changes; stop it with Ctrl-C. `--json` suppresses program output and prints
`{"passed":N,"failed":N,"duration_ms":T,"tests":[{"name":"tests/a.cortex","status":"ok","duration_ms":T}]}`;
with `--list` it prints `{"tests":["tests/a.cortex"]}`.

```bash
cortex test
cortex test my-project --filter math
cortex test --timing
cortex test --json
cortex test --list
cortex test --fail-fast
cortex test --allow-empty
cortex test --test-timeout 10
cortex test --watch
```

## `cortex doctor [PATH] [--json] [--strict]`

Checks the binary version, `cortex.toml`, the entry file, lockfile integrity,
`tests/` and `packages/`. `warn` checks do not fail the command by default;
`error` checks return `1`. The text summary reports the warning count
(`all checks passed (3 warnings)`). `--strict` turns warnings into exit `1`.
`--json` prints
`{"root":"...","ok":true,"warnings":3,"strict":false,"checks":[{"name":"manifest","status":"ok","detail":"..."}]}`.

```bash
cortex doctor
cortex doctor my-project --json
cortex doctor --strict
```

## `cortex migrate [PATH] [--dry-run] [--json FILE]`

Migrates a CharCoal project to Cortex. It rewrites identifiers and unquoted
paths, renames `.coal`/`.coalc` paths and manifests, and leaves `.git`,
`target`, `node_modules`, `dist` and symlinks alone. String literals and
comments are never modified; legacy tokens inside them become manual actions.
Binary files that still contain the old brand are reported for a rebuild.
`--dry-run` prints a per-line diff instead of writing.

Exit codes: `0` migrated with no manual actions, `1` manual actions remain,
`2` invalid path, `3` write failure.

```bash
cortex migrate --dry-run
cortex migrate my-project --json migration-report.json
```

## `cortex repl [--plain] [--timeout SECS | --no-timeout]` / `cortex tui`

Opens the full-screen terminal UI. `--plain` selects the line-oriented REPL,
which is useful in pipes and CI. Each snippet has the same 30-second default
wall-clock limit as `cortex run`; `--timeout 0` and `--no-timeout` disable it.

```bash
cortex repl
cortex repl --plain
```

## `cortex ide [--project DIR] [--port PORT] [--no-open]`

Launches the standalone IDE server and opens a browser. The default port is
`12001`. `CORTEX_IDE_BIN` can point at a specific `cortex-ide` binary.

```bash
cortex ide
cortex ide --project . --port 12002 --no-open
```

See [IDE_PACKAGING.md](IDE_PACKAGING.md) for reproducible artifacts.

## `cortex pkg <command>`

Manages packages from the bundled catalog. Commands operate on the current
project's `cortex.toml`, `packages/` and `cortex.lock`.

| Command | Purpose |
| --- | --- |
| `list [--json]` | List catalog packages and mark installed ones |
| `search QUERY [--json]` | Search name, category and description |
| `info NAME [--json]` | Show metadata |
| `install NAME [--registry URL] [--version X]` | Install from the bundled catalog or a remote registry |
| `remove NAME` | Remove a dependency and its package file |
| `update` | Recompute `cortex.lock` from the manifest |
| `verify [--json]` | Re-hash installed files, check the lockfile and verify package signatures |
| `sign NAME --key FILE [--output FILE]` | Sign an installed package file |
| `trust KEY_FILE [--global]` | Add an Ed25519 public key to the manifest or user-level key ring |
| `untrust KEY_FILE [--global]` | Remove a trusted key |
| `keys [--global]` | List trusted package-signing keys |

`--global` trust commands work outside a project and use
`$XDG_CONFIG_HOME/cortex/trusted-keys.txt` (or `CORTEX_TRUSTED_KEYS_FILE`).
`CORTEX_TRUSTED_KEYS` supplies comma- or whitespace-separated hex keys directly.
A non-empty global trust root takes precedence over project `trusted_keys` for
registry installs and `pkg verify`.

Bundled installs require an exact catalog version. Remote installs fetch the
JSON index, select the highest non-yanked version (or `--version`), verify the
BLAKE3 checksum, then update the manifest and lockfile. `CORTEX_REGISTRY` can
provide the index URL. `update` and `verify` accept installed remote packages;
a manifest version that conflicts with the bundled catalog is rejected.
Package paths and the `packages/` directory must stay inside the project root.

When a trust root is non-empty, `pkg verify` requires a valid
`packages/<name>.cortex.sig` for every dependency. With no trusted keys,
signatures are not enforced. `pkg sign` writes `<package>.cortex.sig`; `pkg trust`
adds a public key to the manifest or, with `--global`, to the user-level trust
root. `pkg verify --json` returns `{"ok":true,"packages":N,"signed":M}` or
`{"ok":false,"error":"..."}`.

```bash
cortex pkg search text
cortex pkg info text_basic --json
cortex pkg install text_basic
cortex pkg install text_basic --force
cortex pkg install remote_pkg --registry https://registry.example/index.json
cortex keygen --out .keys
cortex pkg sign text_basic --key .keys/cortex-signing.key
cortex pkg trust .keys/cortex-signing.pub
cortex pkg trust .keys/cortex-signing.pub --global
cortex pkg verify
```

`--json` returns `{"packages":[...]}` for `list`, `{"query":"...","packages":[...]}`
for `search`, and one package object for `info`. Each object contains `name`,
`version`, `category`, both descriptions and `installed`.

## `cortex ai <command>`

Trains, inspects and runs Cortex language models. The default is CPU; build
with `cuda` or `metal` and pass `--device cuda:N` or
`--device metal:N` for GPU model execution. See [`AI.md`](AI.md) and
[`GPU.md`](GPU.md).

| Command | Purpose |
| --- | --- |
| `train FILE --out DIR` | Train a tokenizer and decoder-only transformer |
| `eval --model DIR FILE` | Report loss and perplexity on a text corpus |
| `serve --model DIR [--bind ADDR] [--cors-origin ORIGIN] [--tls-cert PEM --tls-key PEM] [--allow-cleartext]` | Serve the model over a local HTTP API; non-loopback binds require TLS unless `--allow-cleartext` acknowledges a TLS proxy |
| `normalize TEXT` | Apply Cortex Arabic normalization rules |
| `generate --model DIR PROMPT [--stop TEXT]...` | Sample text with temperature/top-k/top-p, seed, repetition penalty, no-repeat n-grams and stop strings |
| `tokenize --model DIR TEXT` | Print token ids |
| `inspect --model DIR [--json]` | Print config and parameter count without loading weights for Hugging Face models |
| `train-embedding PAIRS --out DIR` | Train a bi-encoder embedding model |
| `embed --model DIR TEXT` | Print an embedding vector |
| `rag index CORPUS --embedding-model DIR` | Build a portable RAG index |
| `rag add CORPUS --index FILE` | Append documents to an existing index |
| `rag search --index FILE QUESTION` | Retrieve chunks without generation |
| `rag query --index FILE QUESTION` | Retrieve chunks and generate an answer |
| `hf splits\|dataset\|model` | Explicit Hugging Face downloads |
| `gpu [--device B] [--size N] [--list]` | Run portable CUDA/Metal/ROCm/WebGPU kernels |

`train` supports `--validation-fraction` (default `0.1`), `--grad-clip`
(default `1.0`), `--warmup`, `--min-lr-ratio` (default `0.1`), `--resume` and
`--arabic-normalization`.
`--resume` reloads `config.json`, `model.safetensors` and `tokenizer.json`
from `--out` and continues training. Optimizer moments are not persisted yet.

```bash
cortex ai train corpus.txt --out model --steps 200 --seq-len 64
cortex ai train corpus.txt --out model --resume --steps 50 --warmup 10
cortex ai eval --model model corpus.txt --batch 8 --seq-len 64
cortex ai normalize "أَهْــلاً ١٢٣"
CORTEX_AI_API_KEY=change-me cortex ai serve --model model --bind 127.0.0.1:8080
cortex ai serve --model model --embedding-model minilm --rag-index corpus.rag \
  --cors-origin https://app.example
cortex ai generate --model model --max-new 64 --stop "</s>" \
  --repetition-penalty 1.15 --no-repeat-ngram 3 "Cortex"
cortex ai inspect --model model --json
cortex ai train-embedding pairs.tsv --out embedding --steps 200
cortex ai rag index docs/ --embedding-model embedding --out corpus.rag
cortex ai rag query --index corpus.rag --embedding-model embedding "ما هي عاصمة مصر؟"
cortex ai gpu --list
cortex ai gpu --device cpu --size 64
cortex ai train corpus.txt --out model --device auto
```

`--device` (or `CORTEX_DEVICE`) accepts `auto`, `cpu`, `cuda:N` and `metal:N`
for model commands. `cortex ai gpu` additionally accepts `rocm:N` and
`webgpu:N` for the portable kernels.

`serve` refuses a non-loopback `--bind` unless `--api-key` or
`CORTEX_AI_API_KEY` is set. It exposes `/healthz`, `/metrics`, `/v1/model`,
`/v1/tokenize` and `/v1/completions`; with `--embedding-model` and
`--rag-index` it also exposes `/v1/embeddings` and `/v1/rag`. See
[`AI.md`](AI.md). `--vocab` must be at least 256 for byte-level BPE.

## `cortex plugin <command>`

Manages project plugins. Bundled plugins are `format`, `lint` and `trace`.

| Command | Purpose |
| --- | --- |
| `list` | Show bundled and configured plugins |
| `add NAME` | Copy a bundled plugin and enable its hooks |
| `remove NAME` | Remove a plugin from the manifest and project |
| `run HOOK` | Run `on_start`, `on_run` or `on_build` for enabled plugins |

```bash
cortex plugin add lint
cortex plugin run on_build
```

## `cortex framework <command>`

Inspects the built-in application templates (also available as
`cortex template`). `list` prints all templates; `info NAME` prints its
dependencies and starter files. Scaffolding happens through
`cortex new --template` (or the `--framework` alias).

```bash
cortex framework list
cortex framework info web
cortex new my-app --template web
```

## Environment

| Variable | Effect |
| --- | --- |
| `CORTEX_IDE_BIN` | Path to the `cortex-ide` binary used by `cortex ide` |
| `CORTEX_IDE_PORT` | Port used when launching `cortex-ide` directly |
| `CORTEX_IDE_HOST` | Bind address for `cortex-ide`; defaults to `127.0.0.1` |
| `CORTEX_IDE_CORS` | Set to `1` to enable permissive CORS for a Vite dev server |
| `CORTEX_IDE_PROJECT` | Project root used when launching `cortex-ide` directly |
| `CORTEX_AI_API_KEY` | Bearer key for `cortex ai serve` |
| `CORTEX_DEVICE` | Default `auto`/`cpu`/`cuda:N`/`metal:N` device for `cortex ai` model and kernel commands |
