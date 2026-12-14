# CharCoal for VS Code

```
⣀⡸⠿⠿⠿⠿⣀⡀ ⣿⡇    ⣿⡇ ⣀⡸⠿⠿⠿⠿⣀⡀ ⣿⡿⠿⠿⠿⠿⣀⡀ ⣀⡸⠿⠿⠿⠿⣀⡀ ⣀⡸⠿⠿⠿⠿⣀⡀ ⣀⡸⠿⠿⠿⠿⣀⡀ ⣿⡇
⣿⡇    ⠛⠃ ⣿⡇    ⣿⡇ ⣿⡇    ⣿⡇ ⣿⡇    ⣿⡇ ⣿⡇    ⠛⠃ ⣿⡇    ⣿⡇ ⣿⡇    ⣿⡇ ⣿⡇
⣿⡇       ⣿⣷⣶⣶⣶⣶⣿⡇ ⣿⣷⣶⣶⣶⣶⣿⡇ ⣿⣷⣶⣶⣶⣶⠉⠁ ⣿⡇       ⣿⡇    ⣿⡇ ⣿⣷⣶⣶⣶⣶⣿⡇ ⣿⡇
⣿⡇    ⣀⡀ ⣿⡇    ⣿⡇ ⣿⡇    ⣿⡇ ⣿⡇ ⠿⢇⣀   ⣿⡇    ⣀⡀ ⣿⡇    ⣿⡇ ⣿⡇    ⣿⡇ ⣿⡇
⠛⢣⣤⣤⣤⣤⠛⠃ ⣿⡇    ⣿⡇ ⣿⡇    ⣿⡇ ⣿⡇  ⠘⠛⣤⡄ ⠛⢣⣤⣤⣤⣤⠛⠃ ⠛⢣⣤⣤⣤⣤⠛⠃ ⣿⡇    ⣿⡇ ⣿⣧⣤⣤⣤⣤⣤⡄
 ⠈⠉⠉⠉⠉   ⠉⠁    ⠉⠁ ⠉⠁    ⠉⠁ ⠉⠁    ⠉⠁  ⠈⠉⠉⠉⠉    ⠈⠉⠉⠉⠉   ⠉⠁    ⠉⠁ ⠉⠉⠉⠉⠉⠉⠉⠁
```

CharCoal language support: syntax highlighting, the `charcoal lsp` language
server, the `charcoal dap` debugger, and the CharCoal brand.

## Features

- Syntax highlighting and language configuration for `.coal` files.
- Language server over stdio (diagnostics, completion, hover, definition,
  references, rename, document formatting).
- Debugger: breakpoints, stepping, stack traces, scopes, variables, evaluate.
- `CharCoal: Show Logo` opens a webview with the Braille wordmark and version.
- Status bar item `$(flame) CharCoal` opens the logo.

## Commands

- `CharCoal: Show Logo`
- `CharCoal: Run File` — runs `charcoal run <file>` in a terminal.
- `CharCoal: Check File` — runs `charcoal check <file>` in a terminal.
- `CharCoal: Restart Language Server`

## Settings

- `charcoal.path` (default `charcoal`): path to the `charcoal` executable.
- `charcoal.lsp.enabled` (default `true`): start `charcoal lsp` for `.coal`.

## Package

```bash
npm install
npx @vscode/vsce package
```

The debugger and language server require the `charcoal` binary on `PATH` (or
`charcoal.path` pointing at it).
