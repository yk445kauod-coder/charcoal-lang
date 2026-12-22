# Modules, packages and plugins

A Cortex project is a directory with a `cortex.toml` manifest. The
manifest names the entry file and records dependencies, frameworks and
plugins. `use` imports are expanded before compilation; installed packages and
plugins are ordinary `.cortex` files inside the project.

## Manifest

```toml
name = "hello"
version = "0.1.0"
entry = "main.cortex"

[dependencies]
text_basic = "0.1.0"

[[plugins]]
name = "lint"
path = "plugins/lint.cortex"
hooks = ["on_start", "on_run", "on_build"]
enabled = true
```

- `name` must be non-empty.
- `version` defaults to `0.1.0`.
- `entry` defaults to `main.cortex` and must be a relative path inside the
  project.
- `dependencies` maps package names to exact catalog versions.
- `[[plugins]]` entries must have safe names; `path` must stay inside the
  project.

Dependency and plugin names may contain ASCII letters, digits, `_` and `-`.
Names starting with `.` and names containing path separators are rejected.

The manifest and the entry file are canonicalized. A symlink that resolves
outside the project root is rejected with an "escapes the project root" error.

## `use` imports

`use` lines are recognized at the top of a file, before any statement. Blank
lines and `#` comments may appear between them.

```cortex
use mathx
use text.case

show sum([1, 2, 3])
```

Resolution rules:

- Dots become directory separators: `use text.case` looks for `text/case`.
- The first candidate is relative to the importing file.
- The search then checks, in order:
  - `packages/<name>.cortex`
  - `packages/<name>/main.cortex`
  - `plugins/<name>.cortex`
  - `plugins/<name>/main.cortex`
  - `src/<name>.cortex`
  - `<name>.cortex` at the project root
- A candidate must be a regular file that canonicalizes inside the project.
  Absolute paths, `..`, `CurDir` components and escaping symlinks are
  rejected.
- Imports are depth-limited; cycles are detected and imported once.
- Imported files are concatenated in dependency order. Diagnostics map each
  line back to its original file.

A missing or invalid import is a project error (`MissingModule` or
`InvalidImport`).

## Packages

The bundled catalog is compiled into the `cortex-pkg` crate. The catalog
contains 100 packages with metadata, versions and exported functions. Package
source is installed as `packages/<name>.cortex`; `cortex pkg info` shows the
exported names.

```bash
cortex pkg list
cortex pkg search text
cortex pkg info text_basic
cortex pkg install text_basic
cortex pkg remove text_basic
```

### Bundled suite

The 100-package catalog includes a named suite of general-purpose packages:

| Package | Purpose |
| --- | --- |
| `tandem` | FIFO queues, priority queues and ring buffers |
| `kairos` | Cron-style scheduling and interval parsing |
| `metamorph` | Guarded finite state machines |
| `verdict` | Forward-chaining rule engine |
| `blueprint` | JSON-schema-style data contracts |
| `argus` | Command-line flag parsing and usage text |
| `keystone` | Layered dotted-key settings |
| `aegis` | Retry, backoff and circuit breakers |
| `polyglot` | Translation catalogs, plurals and RTL |
| `tally` | Exact minor-unit money arithmetic |
| `gauge` | Length, mass, temperature and byte units |
| `almanac` | Gregorian dates, weekdays and Easter |
| `prism` | Hex, RGB and HSL colors with contrast |
| `lens` | Image headers, fit and crop geometry |
| `echo` | Note frequencies, MIDI and WAV headers |
| `cadenza` | Musical scales, chords and transposition |
| `impulse` | Classical motion, forces and energy |
| `reagent` | Molar mass, pH and dilution |
| `helix` | DNA/RNA transforms and translation |
| `nova` | Julian days, moon phase and zodiac |

Every catalog package has at least one executable behavior case in
`packages/behavior.tsv`; the CLI test suite rejects a catalog entry without one.

### Version rules

- A dependency version must match the catalog version exactly.
- `pkg install` and `pkg remove` build a candidate manifest, validate every
  dependency, and only then write package files or the manifest. A bad
  existing dependency cannot leave a partial install.
- `pkg update` resolves and validates all dependencies before writing anything.
- `pkg verify` requires a lock entry for every manifest dependency, re-hashes
  every installed package and rejects a stale lock or version mismatch.
- Installing a package parses its top-level `func` and `class` names and
  rejects a name already exported by another installed package. Nested
  declarations are private to their block. The bundled catalog is tested for
  duplicate exports.

### Lockfile

`cortex.lock` records each package name, version and BLAKE3 checksum. It is
written by `pkg install`, `pkg remove` and `pkg update`. `pkg verify` checks it
against `packages/`.

The lockfile is an integrity record, not a signature. A checksum detects
tampering or accidental drift; it does not prove who published a package.
Use `cortex sign` / `cortex verify` for detached Ed25519 signatures over
package or release bytes.

### Package signatures and the key ring

`cortex.toml` may contain a `trusted_keys` list of 32-byte Ed25519 public keys
(64 hex characters). When the list is non-empty, `pkg verify` requires a valid
`packages/<name>.cortex.sig` for every dependency; a missing, untrusted or
tampered signature fails verification. With no trusted keys, signatures are
ignored for backwards compatibility.

```bash
cortex keygen --out .keys
cortex pkg sign text_basic --key .keys/cortex-signing.key
cortex pkg trust .keys/cortex-signing.pub
cortex pkg verify
```

`pkg untrust` removes a key; `pkg keys` lists the key ring. Signatures cover the
exact package bytes and also record a BLAKE3 checksum.

### Path containment

`packages/`, each package file and each lockfile entry are constrained to the
project root after canonicalization. A symlinked `packages/` directory or a
package file that points outside the project is rejected.

## Plugins

Bundled plugins:

| Name | Hooks | Purpose |
| --- | --- | --- |
| `format` | `on_start`, `on_run`, `on_build` | Format source |
| `lint` | `on_start`, `on_run`, `on_build` | Check source style |
| `trace` | `on_start`, `on_run` | Trace runtime hooks |

`plugin add` copies the plugin to `plugins/<name>.cortex` and appends a
`[[plugins]]` entry with its hooks. `plugin run <hook>` executes the matching
hook for every enabled plugin. Hooks are ordinary Cortex functions named
`<plugin>_<hook>` after import expansion.

## Frameworks

`cortex new NAME --framework NAME` scaffolds one of:

- `blank` — greeting and empty manifest.
- `cli` — command-line starter.
- `web` — URL, HTTP and header packages.
- `ai` — vector, linear-regression, k-NN and metrics packages.
- `robotics` — kinematics and PID packages.
- `game` — grid and score packages.

`cortex framework list` and `cortex framework info NAME` describe them
without creating files. Scaffolding writes `framework.toml`, `main.cortex`,
package files and default `format`/`lint` plugins.

## Standalone programs

A standalone file outside a project has no `use` search path. Use
`cortex build --emit bytecode` for a portable `.cortexc` module, or build an
executable with `cortex build`. A `.cortexc` module is verified before it runs.
