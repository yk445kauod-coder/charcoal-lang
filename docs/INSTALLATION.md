# Installation

Cortex is built from source with Rust. The compiler, VM, CLI and terminal UI
are native binaries. IDE additionally embeds a React + Monaco frontend, so
building IDE requires Node.js; running a prebuilt IDE does not.

## Requirements

A prebuilt release is a self-contained native package. It does **not** require
Rust, Node.js, Python or any other language runtime on the target machine.

Building from source requires:

- Rust **1.88** or newer (the workspace uses edition 2024).
- A C linker/toolchain for your platform.
- Node.js 20+ and npm, only when rebuilding IDE.
- Git, only when installing from a repository clone.

## Prebuilt release

The release page provides packages for:

| Platform | Asset |
| --- | --- |
| Linux x86_64 | `cortex-<version>-linux-x86_64.tar.gz` / `.zip` |
| Linux arm64 | `cortex-<version>-linux-aarch64.tar.gz` / `.zip` |
| macOS Intel | `cortex-<version>-macos-x86_64.tar.gz` / `.zip` |
| macOS Apple Silicon | `cortex-<version>-macos-arm64.tar.gz` / `.zip` |
| Windows x64 | `cortex-<version>-windows-x86_64.tar.gz` / `.zip` |

Each asset has a matching `.sha256` file.

### Linux and macOS

```bash
curl -fsSL https://raw.githubusercontent.com/yk445kauod-coder/charcoal-lang/main/scripts/install.sh \
  | bash -s -- --add-to-path
```

To pin a release, add `--version 4.2.6` before `--add-to-path`.

`--add-to-path` appends the install's `bin` directory to `~/.zshrc`,
`~/.bashrc`, `~/.bash_profile` or `~/.profile`, depending on your shell. Omit it
to only print the directory. Use `--prefix DIR` for another location and
`--archive FILE` for an offline archive.

You can also download an archive, extract it, and run its bundled installer:

```bash
tar -xzf cortex-1.0.0-linux-x86_64.tar.gz
cd cortex-1.0.0
./install.sh --add-to-path
```

Uninstall and remove the PATH block:

```bash
bash scripts/uninstall.sh --prefix "$HOME/.local" --remove-from-path
```

### Windows

PowerShell 5+ and the built-in `tar.exe` (Windows 10 1803+) are enough. The
installer verifies the SHA-256 checksum, installs under
`%LOCALAPPDATA%\Cortex`, registers an uninstall entry and can update the user
PATH.

```powershell
Invoke-WebRequest https://raw.githubusercontent.com/yk445kauod-coder/charcoal-lang/main/scripts/install.ps1 -OutFile install.ps1
powershell -ExecutionPolicy Bypass -File .\install.ps1 -AddToPath
```

Omit `-AddToPath` to leave PATH unchanged. To install from a downloaded archive:

```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1 -Archive .\cortex-1.0.0-windows-x86_64.zip -AddToPath
```

Uninstall from **Settings → Apps → Installed apps → Cortex**, or run:

```powershell
powershell -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\Cortex\uninstall.ps1"
```

The repository is public, so the installers need no token. Set `GH_TOKEN` or
`GITHUB_TOKEN` only for a private mirror; the installer then uses the GitHub
API and `gh release download`.

## Build the CLI

```bash
git clone https://github.com/yk445kauod-coder/charcoal-lang.git
cd charcoal-lang
cargo build --release -p cortex-cli --bins
```

The binaries are:

- `target/release/cortex` — run, check, build, package and project commands.
- `target/release/cortexc` — the compact compiler front end.

Add `target/release` to `PATH` or invoke the binary by path:

```bash
export PATH="$PWD/target/release:$PATH"
cortex --version
```

For development, `cargo build -p cortex-cli --bins` writes to
`target/debug/`.

## Build IDE

IDE is a native binary with an embedded web UI.

```bash
npm --prefix ide ci
npm --prefix ide run build
cargo build --release -p cortex-ide -p cortex-cli
```

Launch it with:

```bash
./target/release/cortex ide
./target/release/cortex ide --project examples/ide-project
```

The UI is served on `http://127.0.0.1:12001` by default. Use `--port` to change
the port and `--no-open` in headless environments. `CORTEX_IDE_BIN` can point
`cortex ide` at a specific `cortex-ide` binary.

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
cargo build --release -p cortex-cli --bins
cortex version
```

The project is pre-1.0: bytecode format 3 is stable within the current line,
but `.cortexc` files are not guaranteed across minor releases. Rebuild them after
an upgrade with `cortex build --emit bytecode`. Re-run
`bash scripts/m1a-acceptance.sh` after changing toolchains or dependencies.

## Platform notes

- **Linux:** x86_64 and arm64 releases are provided. Prebuilt binaries need a
  normal glibc-based distribution; building needs a C toolchain.
- **macOS:** Intel and Apple Silicon releases are provided. The arm64 binary is
  ad-hoc signed; if Gatekeeper blocks a downloaded archive, remove the
  quarantine attribute after extracting it:
  `xattr -dr com.apple.quarantine cortex-1.0.0`.
- **Windows:** x64 releases run on Windows 10/11, including Windows on ARM via
  x64 emulation. Building uses the MSVC toolchain and Visual Studio C++ build
  tools. Executable builds receive an `.exe` suffix automatically.

## Offline builds

Dependencies are resolved by Cargo. After the first successful build, Cargo's
local registry cache is enough for incremental builds. IDE's npm
dependencies are stored in `ide/node_modules`; `npm --prefix ide ci` requires
network access unless a local cache or lockfile mirror is configured.
