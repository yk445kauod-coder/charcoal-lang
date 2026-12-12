# Installation

CharCoal is built from source with Rust. The compiler, VM, CLI and terminal UI
are native binaries. Studio additionally embeds a React + Monaco frontend, so
building Studio requires Node.js; running a prebuilt Studio does not.

## Requirements

- Rust **1.85** or newer (the workspace uses edition 2024).
- A C linker/toolchain for your platform.
- Node.js 20+ and npm, only when rebuilding Studio.
- Git, only when installing from a repository clone.

## Prebuilt release

Download the installer script, inspect it, then run it. The script downloads the
asset for this platform, verifies its SHA-256 checksum and installs into
`~/.local` by default.

```bash
curl -fLO https://raw.githubusercontent.com/yk445kauod-coder/charcoal-v3/main/scripts/install.sh
less install.sh
bash install.sh --version 1.0.0
```

Use `--prefix DIR` for another location and `--archive FILE` for an offline
archive. Uninstall with:

```bash
bash scripts/uninstall.sh --prefix "$HOME/.local"
```

Windows users can run the same scripts from Git Bash; the package includes a
`charcoal-studio.cmd` launcher for `cmd.exe`.

## Build the CLI

```bash
git clone https://github.com/yk445kauod-coder/charcoal-v3.git
cd charcoal-v3
cargo build --release -p charcoal-cli --bins
```

The binaries are:

- `target/release/charcoal` — run, check, build, package and project commands.
- `target/release/charcoalc` — the compact compiler front end.

Add `target/release` to `PATH` or invoke the binary by path:

```bash
export PATH="$PWD/target/release:$PATH"
charcoal --version
```

For development, `cargo build -p charcoal-cli --bins` writes to
`target/debug/`.

## Build Studio

Studio is a native binary with an embedded web UI.

```bash
npm --prefix ide ci
npm --prefix ide run build
cargo build --release -p charcoal-ide -p charcoal-cli
```

Launch it with:

```bash
./target/release/charcoal studio
./target/release/charcoal studio --project examples/ide-project
```

The UI is served on `http://127.0.0.1:12001` by default. Use `--port` to change
the port and `--no-open` in headless environments. `CHARCOAL_IDE_BIN` can point
`charcoal studio` at a specific `charcoal-ide` binary.

## Verify the installation

```bash
bash scripts/m1a-acceptance.sh
python3 scripts/bench.py --check
```

The acceptance script runs formatting, clippy, workspace tests, conformance
cases and the hello-world example. The benchmark check compares against the
checked-in baseline.

## Upgrading a prebuilt install

```bash
bash scripts/install.sh --version 0.2.0
```

The installer replaces the versioned directory and updates the launcher links.

## Upgrading from source

```bash
git pull --ff-only
cargo build --release -p charcoal-cli --bins
charcoal version
```

The project is pre-1.0: bytecode format 1 is stable within the current line,
but `.coalc` files are not guaranteed across minor releases. Rebuild them after
an upgrade with `charcoal build --emit bytecode`. Re-run
`bash scripts/m1a-acceptance.sh` after changing toolchains or dependencies.

## Platform notes

- **Linux:** the default target; no extra system packages are required beyond
  a normal Rust toolchain.
- **macOS:** Apple Silicon and Intel are supported. Install the Xcode command
  line tools before building.
- **Windows:** use a Rust MSVC toolchain and the Visual Studio C++ build tools.
  Executable builds receive an `.exe` suffix automatically.

## Offline builds

Dependencies are resolved by Cargo. After the first successful build, Cargo's
local registry cache is enough for incremental builds. Studio's npm
dependencies are stored in `ide/node_modules`; `npm --prefix ide ci` requires
network access unless a local cache or lockfile mirror is configured.
