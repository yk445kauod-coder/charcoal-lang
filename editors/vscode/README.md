# Cortex for VS Code

```
⣀⡸⠿⠿⠿⠿⣀⡀ ⣿⡇    ⣿⡇ ⣀⡸⠿⠿⠿⠿⣀⡀ ⣿⡿⠿⠿⠿⠿⣀⡀ ⣀⡸⠿⠿⠿⠿⣀⡀ ⣀⡸⠿⠿⠿⠿⣀⡀ ⣀⡸⠿⠿⠿⠿⣀⡀ ⣿⡇
⣿⡇    ⠛⠃ ⣿⡇    ⣿⡇ ⣿⡇    ⣿⡇ ⣿⡇    ⣿⡇ ⣿⡇    ⠛⠃ ⣿⡇    ⣿⡇ ⣿⡇    ⣿⡇ ⣿⡇
⣿⡇       ⣿⣷⣶⣶⣶⣶⣿⡇ ⣿⣷⣶⣶⣶⣶⣿⡇ ⣿⣷⣶⣶⣶⣶⠉⠁ ⣿⡇       ⣿⡇    ⣿⡇ ⣿⣷⣶⣶⣶⣶⣿⡇ ⣿⡇
⣿⡇    ⣀⡀ ⣿⡇    ⣿⡇ ⣿⡇    ⣿⡇ ⣿⡇ ⠿⢇⣀   ⣿⡇    ⣀⡀ ⣿⡇    ⣿⡇ ⣿⡇    ⣿⡇ ⣿⡇
⠛⢣⣤⣤⣤⣤⠛⠃ ⣿⡇    ⣿⡇ ⣿⡇    ⣿⡇ ⣿⡇  ⠘⠛⣤⡄ ⠛⢣⣤⣤⣤⣤⠛⠃ ⠛⢣⣤⣤⣤⣤⠛⠃ ⣿⡇    ⣿⡇ ⣿⣧⣤⣤⣤⣤⣤⡄
 ⠈⠉⠉⠉⠉   ⠉⠁    ⠉⠁ ⠉⠁    ⠉⠁ ⠉⠁    ⠉⠁  ⠈⠉⠉⠉⠉    ⠈⠉⠉⠉⠉   ⠉⠁    ⠉⠁ ⠉⠉⠉⠉⠉⠉⠉⠁
```

Cortex language support: syntax highlighting, the `cortex lsp` language
server, the `cortex dap` debugger, and the Cortex brand.

## Features

- Syntax highlighting and language configuration for `.cortex` files.
- Language server over stdio (diagnostics, completion, hover, definition,
  references, rename, document formatting).
- Debugger: breakpoints, stepping, stack traces, scopes, variables, evaluate.
- `Cortex: Show Logo` opens a webview with the Braille wordmark and version.
- Status bar item `$(flame) Cortex` opens the logo.

## Commands

- `Cortex: Show Logo`
- `Cortex: Run File` — runs `cortex run <file>` in a terminal.
- `Cortex: Check File` — runs `cortex check <file>` in a terminal.
- `Cortex: Restart Language Server`

## Settings

- `cortex.path` (default `cortex`): path to the `cortex` executable.
- `cortex.lsp.enabled` (default `true`): start `cortex lsp` for `.cortex`.

## Package

```bash
npm install
npx @vscode/vsce package
```

The debugger and language server require the `cortex` binary on `PATH` (or
`cortex.path` pointing at it).
