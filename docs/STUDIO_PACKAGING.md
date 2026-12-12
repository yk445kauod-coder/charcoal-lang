# Studio packaging

`scripts/package-studio.sh` builds the Studio frontend, the `charcoal` CLI,
`charcoal-ide` and `charcoal-lsp`, then writes a versioned archive with a
SHA-256 checksum.

## Prerequisites

- Rust toolchain from `rust-toolchain.toml` or a compatible stable release.
- Node.js 20 or newer, with npm.
- A POSIX shell (`bash`) and `tar`; `sha256sum` or `shasum` for checksums.

## Build

```bash
bash scripts/package-studio.sh
```

The script runs `npm --prefix ide ci` (lockfile install), builds the frontend,
builds the release binaries, and packages them under `dist/`.

Options:

```bash
PROFILE=debug bash scripts/package-studio.sh   # debug binaries
SKIP_NPM_INSTALL=1 bash scripts/package-studio.sh  # reuse node_modules
```

## Output

```
dist/charcoal-studio-<version>/
  README.md
  bin/charcoal
  bin/charcoal-ide
  bin/charcoal-lsp
  bin/charcoal-studio
  bin/charcoal-studio.cmd
  docs/*.md
  examples/ide-project/
dist/charcoal-studio-<version>.tar.gz
dist/charcoal-studio-<version>.tar.gz.sha256
```

The local archive keeps the generic name. The release workflow renames it to
`charcoal-studio-<version>-<target>.tar.gz` so assets from different platforms
do not collide.

`bin/charcoal-studio` is a launcher for `charcoal studio`.

## Verify

```bash
cd dist
sha256sum -c charcoal-studio-<version>.tar.gz.sha256
tar -xzf charcoal-studio-<version>.tar.gz
./charcoal-studio-<version>/bin/charcoal-studio --no-open
```

## Reproducibility

- Frontend dependencies come from `ide/package-lock.json` via `npm ci`.
- Rust dependencies come from `Cargo.lock`.
- The archive uses sorted names, a fixed timestamp and `gzip -n`, so repeated
  packaging of the same binaries produces the same SHA-256.
- Compiler and Node versions still affect the binaries themselves. Build each
  platform artifact on that platform with the pinned toolchain; cross-compiling
  Studio is not supported by this script.

Signing, installers and per-platform release automation are future work.
