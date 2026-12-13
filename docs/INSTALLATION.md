# Installation

CharCoal is built from source with Rust. The compiler, VM, CLI and terminal UI
are native binaries. IDE additionally embeds a React + Monaco frontend, so
building IDE requires Node.js; running a prebuilt IDE does not.

## Requirements

A prebuilt release is a self-contained native package. It does **not** require
Rust, Node.js, Python or any other language runtime on the target machine.

Building from source requires:

- Rust **1.85** or newer (the workspace uses edition 2024).
- A C linker/toolchain for your platform.
- Node.js 20+ and npm, only when rebuilding IDE.
- Git, only when installing from a repository clone.

## Prebuilt release

The release page provides packages for:

| Platform | Asset |
| --- | --- |
| Linux x86_64 | `charcoal-<version>-linux-x86_64.tar.gz` / `.zip` |
| Linux arm64 | `charcoal-<version>-linux-aarch64.tar.gz` / `.zip` |
| macOS Intel | `charcoal-<version>-macos-x86_64.tar.gz` / `.zip` |
| macOS Apple Silicon | `charcoal-<version>-macos-arm64.tar.gz` / `.zip` |
| Windows x64 | `charcoal-<version>-windows-x86_64.tar.gz` / `.zip` |

Each asset has a matching `.sha256` file.

### Linux and macOS

```bash
curl -fsSL -H "Authorization: Bearer $GH_TOKEN" -o install.sh https://raw.githubusercontent.com/yk445kauod-coder/charcoal-lang/main/scripts/install.sh
less install.sh
bash install.sh --version 1.0.0 --add-to-path
```

`--add-to-path` appends the install's `bin` directory to `~/.zshrc`,
`~/.bashrc`, `~/.bash_profile` or `~/.profile`, depending on your shell. Omit it
to only print the directory. Use `--prefix DIR` for another location and
`--archive FILE` for an offline archive.

You can also download an archive, extract it, and run its bundled installer:

```bash
tar -xzf charcoal-1.0.0-linux-x86_64.tar.gz
cd charcoal-1.0.0
./install.sh --add-to-path
```

Uninstall and remove the PATH block:

```bash
bash scripts/uninstall.sh --prefix "$HOME/.local" --remove-from-path
```

### Windows

PowerShell 5+ and the built-in `tar.exe` (Windows 10 1803+) are enough. The
installer verifies the SHA-256 checksum, installs under
`%LOCALAPPDATA%\CharCoal`, registers an uninstall entry and can update the user
PATH.

```powershell
Invoke-WebRequest https://raw.githubusercontent.com/yk445kauod-coder/charcoal-lang/main/scripts/install.ps1 -Headers @{ Authorization = "Bearer $env:GH_TOKEN" } -OutFile install.ps1
powershell -ExecutionPolicy Bypass -File .\install.ps1 -AddToPath
```

Omit `-AddToPath` to leave PATH unchanged. To install from a downloaded archive:

```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1 -Archive .\charcoal-1.0.0-windows-x86_64.zip -AddToPath
```

Uninstall from **Settings → Apps → Installed apps → CharCoal**, or run:

```powershell
powershell -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\CharCoal\uninstall.ps1"
```

For the private repository, set `GH_TOKEN` or `GITHUB_TOKEN` before running an
installer; it downloads assets through the GitHub API.

## Build the CLI

```bash
git clone https://github.com/yk445kauod-coder/charcoal-lang.git
cd charcoal-lang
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

## Build IDE

IDE is a native binary with an embedded web UI.

```bash
npm --prefix ide ci
npm --prefix ide run build
cargo build --release -p charcoal-ide -p charcoal-cli
```

Launch it with:

```bash
./target/release/charcoal ide
./target/release/charcoal ide --project examples/ide-project
```

The UI is served on `http://127.0.0.1:12001` by default. Use `--port` to change
the port and `--no-open` in headless environments. `CHARCOAL_IDE_BIN` can point
`charcoal ide` at a specific `charcoal-ide` binary.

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

- **Linux:** x86_64 and arm64 releases are provided. Prebuilt binaries need a
  normal glibc-based distribution; building needs a C toolchain.
- **macOS:** Intel and Apple Silicon releases are provided. The arm64 binary is
  ad-hoc signed; if Gatekeeper blocks a downloaded archive, remove the
  quarantine attribute after extracting it:
  `xattr -dr com.apple.quarantine charcoal-1.0.0`.
- **Windows:** x64 releases run on Windows 10/11, including Windows on ARM via
  x64 emulation. Building uses the MSVC toolchain and Visual Studio C++ build
  tools. Executable builds receive an `.exe` suffix automatically.

## Offline builds

Dependencies are resolved by Cargo. After the first successful build, Cargo's
local registry cache is enough for incremental builds. IDE's npm
dependencies are stored in `ide/node_modules`; `npm --prefix ide ci` requires
network access unless a local cache or lockfile mirror is configured.
