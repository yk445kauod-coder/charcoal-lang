# Branding workstream handoff

## What was built

- **ASCII-LOGO** (`examples/ascii_logo`): a CharCoal-only PNG/JPG to
  ASCII/blocks/Braille converter with a one-line launcher, sample assets,
  integration tests, and deterministic archives (`scripts/package-ascii-logo.sh`).
- **TUI**: Braille wordmark header (large at >=90x32, capped at 40% of the
  screen), `:logo`, `:header`/`F4`, compact REPL banner.
- **IDE**: Braille wordmark on the welcome screen, an About modal, a logo
  button; `.welcome-ascii` is LTR, preformatted and hidden below 760px.
- **VS Code**: language client for `charcoal lsp`, `Show Logo` webview, run /
  check / restart commands, `charcoal.path` and `charcoal.lsp.enabled`,
  status bar item, 128px icon, packaged `.vsix`.
- **Code-OSS kit** (`editors/vscode-oss`): idempotent `apply-branding.sh`,
  `build.sh`, platform icons (PNG/ICO/ICNS), trademark `NOTICE.md`.
- **Core fixes**: bundle launchers forward `args()`; `exit(code)` sets the
  process status and cannot be caught.

## What was verified

- `cargo fmt --check` clean; `cargo clippy --workspace --all-targets -D warnings`
  clean; `cargo test --workspace` = 326 passed, 0 failed.
- `node --check editors/vscode/extension.js` passes; `npx @vscode/vsce package`
  produced `charcoal-language-0.2.0.vsix`.
- `bash -n` passes for `apply-branding.sh`, `build.sh`,
  `package-ascii-logo.sh`; `apply-branding.sh` ran twice on a fake checkout and
  produced the same branded `product.json` and icons (idempotent).
- ASCII app tested for PNG/JPG, ASCII/blocks/Braille at 32/160/240 columns,
  custom ramp, aspect, invert, `--out`, Arabic slogan, and exit code 2 on user
  errors. Archives were extracted and `run.sh` rendered the sample.
- Browser screenshots: `preview/ide-welcome.png`, `preview/ide-about.png`.
  TUI text snapshots: `preview/tui-large.txt`, `preview/tui-compact.txt`.

## Local artifact checksums

Built with the local debug `charcoal` runtime:

```
4e5614fb3c94ccd3bc8e7b328d35ab04304cf5c2f7bb364256c83600ea4c28fd  ascii-logo-1.2.0-linux-x86_64.tar.gz
a6679b9390056b9c415c5fe24e561807a51098edfcf35ac34e3035fde131e016  ascii-logo-1.2.0-source.tar.gz
```

## Real builds (verified)

- **VSIX**: installed into a portable VS Code with
  `code --install-extension charcoal-language-0.2.0.vsix`; it registers as
  `charcoal-lang.charcoal-language@0.2.0`.
- **Code-OSS**: `apply-branding.sh` + `pnpm install` (3m) + `pnpm gulp compile`
  (1.3m) + `pnpm gulp vscode-linux-x64-min` (3.7m) produced a 1.3 GB
  `VSCode-linux-x64`. The binary is `bin/charcoal-oss`; `--version` reports
  `1.152.0`. `product.json` is branded (`CharCoal`, `charcoal-oss`,
  `.charcoal-oss`, telemetry off), the Linux icon is in place, and
  `extensions/charcoal/dist/extension.js` is bundled.
- Code-OSS refuses built-in extensions with production dependencies, so the
  extension is bundled with esbuild into `dist/extension.js` (no runtime
  `node_modules`). `apply-branding.sh` rebuilds it if missing.
- Toolchain used: Node 24.22.3 (matches Code-OSS `.nvmrc`), pnpm 12.26.0 (from
  `packageManager`), and `build-essential libx11-dev libxkbfile-dev
  libsecret-1-dev libkrb5-dev pkg-config`.
- **Screenshot**: `preview/code-oss-welcome.png` shows the built `charcoal-oss`
  with `examples/ascii_logo/main.coal` open and language mode `CharCoal`.
- Copilot built-ins are removed; `defaultChatAgent` is kept because removing it
  blanked the workbench. Hide the chat panel with
  `"chat.disableAIFeatures": true` if desired.
- The OS/desktop icon is the CharCoal emblem; the in-title-bar glyph is a
  workbench codicon (still VS Code), a deeper asset than `product.json`.

## What remains

- The Code-OSS output was built in `/workspace/build` and is not committed
  (1.3 GB). Rebuild with `editors/vscode-oss/build.sh` or the commands above.
- Platform-native icons (ICO/ICNS) are generated from the same emblem; replace
  them with platform art if desired.
- Braille rendering depends on the terminal font; the wordmark targets ~80
  columns and is hidden in narrow IDE windows.
- A desktop screenshot of `charcoal-oss` needs a display server (Xvfb/Wayland);
  the headless `--version`, `product.json` and icon checks are the evidence.
