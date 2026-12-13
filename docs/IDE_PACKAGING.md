# IDE packaging

`scripts/package-ide.sh` builds the IDE frontend, the `charcoal` CLI,
`charcoal-ide` and `charcoal-lsp`, then writes a versioned archive with a
SHA-256 checksum.

## Prerequisites

- Rust toolchain from `rust-toolchain.toml` or a compatible stable release.
- Node.js 20 or newer, with npm.
- A POSIX shell (`bash`) and `tar`; `sha256sum` or `shasum` for checksums.

## Build

```bash
bash scripts/package-ide.sh
```

The script runs `npm --prefix ide ci` (lockfile install), builds the frontend,
builds the release binaries, and packages them under `dist/`.

Options:

```bash
PROFILE=debug bash scripts/package-ide.sh   # debug binaries
SKIP_NPM_INSTALL=1 bash scripts/package-ide.sh  # reuse node_modules
```

## Output

```
dist/charcoal-<version>/
  README.md
  bin/charcoal
  bin/charcoal-ide
  bin/charcoal-lsp
  docs/*.md
  examples/ide-project/
dist/charcoal-<version>.tar.gz
dist/charcoal-<version>.tar.gz.sha256
```

The local archive keeps the generic name. The release workflow renames it to
`charcoal-<version>-<target>.tar.gz` so assets from different platforms
do not collide.

Run `bin/charcoal` for the CLI, `bin/charcoal-ide` for the IDE, or
`bin/charcoal ide` to launch the IDE from the CLI.

## Verify

```bash
cd dist
sha256sum -c charcoal-<version>.tar.gz.sha256
tar -xzf charcoal-<version>.tar.gz
./charcoal-<version>/bin/charcoal version --json
./charcoal-<version>/bin/charcoal ide --no-open
```

## Reproducibility

- Frontend dependencies come from `ide/package-lock.json` via `npm ci`.
- Rust dependencies come from `Cargo.lock`.
- The archive uses sorted names, a fixed timestamp and `gzip -n`, so repeated
  packaging of the same binaries produces the same SHA-256.
- Compiler and Node versions still affect the binaries themselves. The release
  workflow builds each platform on its native runner; local cross-packaging can
  supply prebuilt binaries through `CHARCOAL_BIN_DIR` and `SKIP_CARGO_BUILD=1`.

Installers live in `scripts/install.sh`, `scripts/install.ps1`,
`scripts/uninstall.sh` and `scripts/uninstall.ps1`; per-platform release
automation lives in `.github/workflows/release.yml`.
