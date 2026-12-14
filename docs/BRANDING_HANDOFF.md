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

## What remains

- A real Code-OSS build (`build.sh`) needs the Code-OSS toolchain and several
  GB of dependencies; the kit and instructions are delivered, no binary is
  fabricated.
- The VSIX is committed for convenience; rebuild it with `npx @vscode/vsce
  package` after changing the extension.
- Braille rendering depends on the terminal font; the wordmark targets ~80
  columns and is hidden in narrow IDE windows.
