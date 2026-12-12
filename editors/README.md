# Editor support

Syntax highlighting for `.coal` files. These packages are highlighting-only;
diagnostics and completion come from `charcoal check` and Studio.

## VS Code

Install the folder as a local extension:

```bash
code --install-extension editors/vscode
```

Or copy it to `~/.vscode/extensions/charcoal-language`. The package declares
the `charcoal` language, `.coal` files, line comments, brackets and
indentation rules.

## Neovim / Vim

Copy the runtime files into your config:

```bash
mkdir -p ~/.config/nvim/syntax ~/.config/nvim/ftdetect
cp editors/nvim/syntax/coal.vim ~/.config/nvim/syntax/
cp editors/nvim/ftdetect/coal.vim ~/.config/nvim/ftdetect/
```

For Vim, use `~/.vim/syntax` and `~/.vim/ftdetect`. The filetype is `coal`.

## Sublime Text

Copy `CharCoal.sublime-syntax` into a package directory:

```bash
mkdir -p "$HOME/Library/Application Support/Sublime Text/Packages/CharCoal"
cp editors/sublime/CharCoal.sublime-syntax \
  "$HOME/Library/Application Support/Sublime Text/Packages/CharCoal/"
```

On Linux the package directory is usually
`~/.config/sublime-text/Packages/CharCoal`.

## Scope names

The grammars use `source.charcoal`. Keywords, natural-language operators,
function and class declarations, strings, numbers, comments and punctuation
have standard TextMate scopes so existing themes work without changes.
