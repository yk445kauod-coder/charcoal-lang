# Editor support

Syntax highlighting for `.cortex` files. Diagnostics, completion and go to
definition are available from the language server (`cortex lsp`); see
[LSP.md](../docs/LSP.md).

## VS Code

Install the folder as a local extension:

```bash
code --install-extension editors/vscode
```

Or copy it to `~/.vscode/extensions/cortex-language`. The package declares
the `cortex` language, `.cortex` files, line comments, brackets and
indentation rules.

## Neovim / Vim

Copy the runtime files into your config:

```bash
mkdir -p ~/.config/nvim/syntax ~/.config/nvim/ftdetect
cp editors/nvim/syntax/cortex.vim ~/.config/nvim/syntax/
cp editors/nvim/ftdetect/cortex.vim ~/.config/nvim/ftdetect/
```

For Vim, use `~/.vim/syntax` and `~/.vim/ftdetect`. The filetype is `cortex`.

## Sublime Text

Copy `Cortex.sublime-syntax` into a package directory:

```bash
mkdir -p "$HOME/Library/Application Support/Sublime Text/Packages/Cortex"
cp editors/sublime/Cortex.sublime-syntax \
  "$HOME/Library/Application Support/Sublime Text/Packages/Cortex/"
```

On Linux the package directory is usually
`~/.config/sublime-text/Packages/Cortex`.

## Scope names

The grammars use `source.cortex`. Keywords, natural-language operators,
function and class declarations, strings, numbers, comments and punctuation
have standard TextMate scopes so existing themes work without changes.
