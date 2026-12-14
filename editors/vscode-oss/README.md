# CharCoal OSS (Code-OSS branding kit)

Build a **CharCoal-branded** editor from the open-source Code-OSS sources. This
is a kit, not a prebuilt binary: it patches a Code-OSS checkout, installs the
CharCoal extension as a built-in, and documents the build.

## Prerequisites

- Node.js from `.nvmrc` and pnpm via `corepack enable` (the version is pinned by `packageManager`)
- A Code-OSS checkout: `git clone --depth 1 https://github.com/microsoft/vscode.git`
- Linux build dependencies: `build-essential libx11-dev libxkbfile-dev
  libsecret-1-dev libkrb5-dev pkg-config`.

## Quick start

```bash
bash editors/vscode-oss/build.sh            # clones into ./build, patches, builds
# or point it at an existing checkout:
bash editors/vscode-oss/build.sh /path/to/work
```

Manual steps:

```bash
git clone --depth 1 https://github.com/microsoft/vscode.git charcoal-ide
cd charcoal-ide
bash ../editors/vscode-oss/apply-branding.sh .
corepack enable
pnpm install
pnpm gulp compile
pnpm gulp vscode-linux-x64-min
```

The output is `VSCode-linux-x64/` next to the checkout. Rename or repackage it
as `CharCoal-linux-x64`.

## What `apply-branding.sh` does

- Merges CharCoal keys into `product.json`: `nameShort`, `nameLong`,
  `applicationName`, `dataFolderName`, `urlProtocol`, `win32MutexName`,
  `win32DirName`, `win32NameVersion`, `win32RegValueName`, license/report URLs,
  and `enableTelemetry: false`.
- Copies `branding/charcoal-256.png`, `charcoal.ico` and `charcoal.icns` into
  `resources/{linux,win32,darwin}`.
- Installs `editors/vscode` as a built-in extension under `extensions/charcoal`
  and runs `npm install --omit=dev` for its language client.
- Adds the Braille wordmark (`charcoal-logo.txt`).
- Is idempotent: re-running resets the built-in extension and rewrites keys.

## Limitations

- No marketplace, no Microsoft services, no telemetry. The result is
  **CharCoal OSS**, not "VS Code".
- The `charcoal` binary must be on `PATH` (or set `charcoal.path`) for the
  language server, debugger and run/check commands.
- Platform icons: PNG (Linux), ICO (Windows) and ICNS (macOS) are generated
  from the same emblem; replace them with platform-native art if needed.

See `NOTICE.md` for trademark and licensing rules.

## Verified build

The kit was built end to end with Node 24.22.3 and pnpm 12.26.0:

- `pnpm install` (~3 min), `pnpm gulp compile` (~1.3 min),
  `pnpm gulp vscode-linux-x64-min` (~3.7 min).
- Output: `VSCode-linux-x64/` (1.3 GB), binary `bin/charcoal-oss`, which
  reports version 1.152.0.
- The built-in `extensions/charcoal` uses the bundled `dist/extension.js`
  (esbuild), because Code-OSS rejects built-ins with production dependencies.
