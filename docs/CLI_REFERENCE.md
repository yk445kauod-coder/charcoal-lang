# CharCoal CLI reference

`charcoal` runs, checks and builds CharCoal programs and projects. Run
`charcoal --help` or `charcoal <command> --help` for the exact option list.

## Global behavior

- With no command, `charcoal` opens the terminal UI (same as `charcoal repl`).
- `charcoal run`, `check`, `build` and `test` accept a file, a project
  directory, or nothing.
- With no path, the CLI searches upward for `charcoal.toml`; without one it
  uses `main.coal` in the current directory.
- User errors exit with `1`. A missing launcher or another tool failure exits
  with `2`.

## `charcoal run [FILE] [--json] [--fuel N] [--heap BYTES] [--sandbox] [--sandbox-root DIR] [ARGS...]`

Runs a `.coal` source file or a compiled `.coalc` module.

- A file inside a project resolves `use` imports against that project.
- A standalone `.coal` file runs without a project.
- A directory uses its manifest entry.
- `--json` prints diagnostics as JSON.
- `--fuel N` sets the VM instruction budget (default 100000000).
- `--heap BYTES` sets the heap limit (default 67108864).
- `--sandbox` confines `read_file`, `write_file`, `file_exists`, `read_dir` and
  `stat` to the project directory; absolute paths and `..` escapes are rejected.
- `--sandbox-root DIR` sets an explicit sandbox root (implies `--sandbox`).
- Arguments after the file are exposed to the program as `args()`.

```bash
charcoal run
charcoal run main.coal
charcoal run my-project
charcoal run build/app.coalc
charcoal run app.coal alpha beta
charcoal run --sandbox app.coal
charcoal run --sandbox-root /srv/app app.coal
```

## `charcoal check [FILE] [--json]`

Lexes, parses, resolves and verifies without executing. Returns `1` when any
diagnostic is produced.

```bash
charcoal check main.coal
charcoal check . --json
```

`check` accepts `.coal` sources only.

## `charcoal build [SOURCE] [-o OUTPUT] [--emit exe|bytecode]`

Compiles a source file into either:

- `exe` (default): a standalone launcher with the bytecode appended. The
  launcher is the `charcoal` binary next to the running executable.
- `bytecode`: a portable `.coalc` module.

Defaults are `SOURCE` without its extension for executables and
`SOURCE.coalc` for bytecode. The build refuses to overwrite the source file.
`--emit bytecode` is the documented spelling; `--bytecode` remains as a hidden
compatibility flag.

```bash
charcoal build main.coal
charcoal build main.coal -o build/app
charcoal build main.coal --emit bytecode
```

## `charcoal debug [FILE] [--break LINE]... [--fuel N]`

Runs a program under the breakpoint debugger. See [DEBUGGER.md](DEBUGGER.md)
for commands and limitations.

```bash
charcoal debug main.coal
charcoal debug --break 12 --break 20 main.coal
```

## `charcoal fmt [PATH] [--check]`

Formats `.coal` files by normalizing line endings, trailing whitespace and the
final newline. `--check` writes nothing and exits `1` if any file would change.
See [FORMATTER.md](FORMATTER.md) for the exact rules and skipped directories.

```bash
charcoal fmt main.coal
charcoal fmt --check .
```

## `charcoal lint [PATH] [--json] [--fix]`

Runs the compiler front end and style checks. Reports `file:line:column: code
message` or a JSON array. Exits `1` when issues remain. `--fix` applies the
same whitespace-only normalization as `charcoal fmt`, then reports remaining
issues.

```bash
charcoal lint .
charcoal lint --json main.coal
charcoal lint --fix .
```

## `charcoal lsp`

Runs the language server on stdin/stdout. See [LSP.md](LSP.md) for editor
configuration, capabilities and limitations.

```bash
charcoal lsp
```

The standalone `charcoal-lsp` binary behaves identically.

## `charcoal keygen [--out DIR] [--force]`

Creates `charcoal-signing.key` (PKCS#8 Ed25519 private key, hex) and
`charcoal-signing.pub` (raw public key, hex). The private key is written with
mode `0600` on Unix. The command refuses to overwrite an existing pair unless
`--force` is passed. Only the public key is printed.

```bash
charcoal keygen --out .keys
```

## `charcoal sign FILE [--key FILE] [--output FILE]`

Signs the exact bytes of `FILE` and writes a JSON signature (default
`FILE.sig`) containing the algorithm, public key, signature and BLAKE3 checksum.
The default private key is `charcoal-signing.key`.

```bash
charcoal sign dist/charcoal-<version>-linux-x86_64.tar.gz --key .keys/charcoal-signing.key
```

## `charcoal verify FILE [--signature FILE] [--public-key FILE]`

Verifies the Ed25519 signature and recomputes the BLAKE3 checksum. Pass
`--public-key` to pin the trusted key; without it, the public key embedded in
the signature file is used, which only proves the signature is self-consistent.

```bash
charcoal verify dist/charcoal-<version>-linux-x86_64.tar.gz \
  --signature dist/charcoal-<version>-linux-x86_64.tar.gz.sig \
  --public-key .keys/charcoal-signing.pub
```

## `charcoal version [--json]`

Prints the CLI version and the bytecode format version.

```bash
charcoal version
charcoal version --json
```

`--json` is intended for installers and upgrade checks:

```json
{"name":"charcoal","version":"1.0.0","bytecode_format":1}
```

## `charcoal new NAME [--framework NAME] [--template NAME]`

Creates a project directory containing `charcoal.toml`, `main.coal` and, for
non-blank frameworks, package dependencies and starter code. The directory
must not already exist.

Frameworks: `blank`, `cli`, `web`, `ai`, `robotics`, `game`.

```bash
charcoal new hello
charcoal new api --framework web
```

## `charcoal test [PATH] [--filter TEXT] [--json] [--fail-fast] [--list]`

Runs every `.coal` file under `tests/` as an independent program. Symlinked
test files are skipped. Each file is reported as `ok` or `FAILED`; the command
returns `1` if any test fails. `--filter` keeps paths containing `TEXT`,
`--fail-fast` stops at the first failure, and `--list` prints discovered tests
without running them. `--json` suppresses program output and prints
`{"passed":N,"failed":N,"tests":[{"name":"tests/a.coal","status":"ok"}]}`;
with `--list` it prints `{"tests":["tests/a.coal"]}`.

```bash
charcoal test
charcoal test my-project --filter math
charcoal test --json
charcoal test --list
charcoal test --fail-fast
```

## `charcoal doctor [PATH] [--json]`

Checks the binary version, `charcoal.toml`, the entry file, lockfile integrity,
`tests/` and `packages/`. `warn` checks do not fail the command; `error` checks
return `1`. `--json` prints
`{"root":"...","ok":true,"checks":[{"name":"manifest","status":"ok","detail":"..."}]}`.

```bash
charcoal doctor
charcoal doctor my-project --json
```

## `charcoal repl [--plain]` / `charcoal tui`

Opens the full-screen terminal UI. `--plain` selects the line-oriented REPL,
which is useful in pipes and CI.

```bash
charcoal repl
charcoal repl --plain
```

## `charcoal ide [--project DIR] [--port PORT] [--no-open]`

Launches the standalone IDE server and opens a browser. The default port is
`12001`. `CHARCOAL_IDE_BIN` can point at a specific `charcoal-ide` binary.

```bash
charcoal ide
charcoal ide --project . --port 12002 --no-open
```

See [IDE_PACKAGING.md](IDE_PACKAGING.md) for reproducible artifacts.

## `charcoal pkg <command>`

Manages packages from the bundled catalog. Commands operate on the current
project's `charcoal.toml`, `packages/` and `charcoal.lock`.

| Command | Purpose |
| --- | --- |
| `list [--json]` | List catalog packages and mark installed ones |
| `search QUERY [--json]` | Search name, category and description |
| `info NAME [--json]` | Show metadata |
| `install NAME [--registry URL] [--version X]` | Install from the bundled catalog or a remote registry |
| `remove NAME` | Remove a dependency and its package file |
| `update` | Recompute `charcoal.lock` from the manifest |
| `verify [--json]` | Re-hash installed files, check the lockfile and verify package signatures |
| `sign NAME --key FILE [--output FILE]` | Sign an installed package file |
| `trust KEY_FILE` | Add an Ed25519 public key to the manifest key ring |
| `untrust KEY_FILE` | Remove a trusted key |
| `keys` | List trusted package-signing keys |

Bundled installs require an exact catalog version. Remote installs fetch the
JSON index, select the highest non-yanked version (or `--version`), verify the
BLAKE3 checksum, then update the manifest and lockfile. `CHARCOAL_REGISTRY` can
provide the index URL. `update` and `verify` accept installed remote packages;
a manifest version that conflicts with the bundled catalog is rejected.
Package paths and the `packages/` directory must stay inside the project root.

When `charcoal.toml` has a non-empty `trusted_keys` list, `pkg verify` requires
a valid `packages/<name>.coal.sig` for every dependency. With no trusted keys,
signatures are not enforced. `pkg sign` writes `<package>.coal.sig`; `pkg trust`
adds a public key to the manifest. `pkg verify --json` returns
`{"ok":true,"packages":N,"signed":M}` or `{"ok":false,"error":"..."}`.

```bash
charcoal pkg search text
charcoal pkg info text_basic --json
charcoal pkg install text_basic
charcoal pkg install remote_pkg --registry https://registry.example/index.json
charcoal keygen --out .keys
charcoal pkg sign text_basic --key .keys/charcoal-signing.key
charcoal pkg trust .keys/charcoal-signing.pub
charcoal pkg verify
```

`--json` returns `{"packages":[...]}` for `list`, `{"query":"...","packages":[...]}`
for `search`, and one package object for `info`. Each object contains `name`,
`version`, `category`, both descriptions and `installed`.

## `charcoal plugin <command>`

Manages project plugins. Bundled plugins are `format`, `lint` and `trace`.

| Command | Purpose |
| --- | --- |
| `list` | Show bundled and configured plugins |
| `add NAME` | Copy a bundled plugin and enable its hooks |
| `remove NAME` | Remove a plugin from the manifest and project |
| `run HOOK` | Run `on_start`, `on_run` or `on_build` for enabled plugins |

```bash
charcoal plugin add lint
charcoal plugin run on_build
```

## `charcoal framework <command>`

Inspects the built-in application templates (also available as
`charcoal template`). `list` prints all templates; `info NAME` prints its
dependencies and starter files. Scaffolding happens through
`charcoal new --template` (or the `--framework` alias).

```bash
charcoal framework list
charcoal framework info web
charcoal new my-app --template web
```

## Environment

| Variable | Effect |
| --- | --- |
| `CHARCOAL_IDE_BIN` | Path to the `charcoal-ide` binary used by `charcoal ide` |
| `CHARCOAL_IDE_PORT` | Port used when launching `charcoal-ide` directly |
| `CHARCOAL_IDE_HOST` | Bind address for `charcoal-ide`; defaults to `127.0.0.1` |
| `CHARCOAL_IDE_CORS` | Set to `1` to enable permissive CORS for a Vite dev server |
| `CHARCOAL_IDE_PROJECT` | Project root used when launching `charcoal-ide` directly |
