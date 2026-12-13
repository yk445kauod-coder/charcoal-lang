# Language server

`charcoal lsp` (or the `charcoal-lsp` binary) speaks the Language Server
Protocol over stdin/stdout. It is dependency-free and uses full-document
synchronization.

## Capabilities

- **Diagnostics** on open and change, produced by the real compiler pipeline
  (lexer, parser, resolver, bytecode verifier) plus style checks CHC900–CHC903.
  Compiler messages include the English and Arabic text and the `CHC` code;
  style diagnostics are warnings.
- **Completion** for keywords, core built-ins and identifiers already present
  in the document. The current word prefix filters the list.
- **Go to definition** for functions, classes, properties, `set`/`let`
  bindings and simple `name = value` assignments. Definitions in imported
  modules are resolved through leading `use` statements, including nested
  imports and `packages/`/`plugins/` lookups.
- **Hover** for keywords, common built-ins, and local or imported function and
  binding definitions.
- **References** for identifier tokens in the current file and its imported
  modules. Strings and comments are ignored.
- **Rename** returns a `WorkspaceEdit` across the current file and imports;
  keywords and invalid identifiers are rejected.
- **Formatting** returns a full-document edit using the same whitespace-only
  formatter as `charcoal fmt`; already-clean documents return no edits.
- **Semantic tokens** classify keywords, declared function/class/property names,
  variables, builtins, strings, numbers and operators. Lengths use UTF-16 code
  units, as required by LSP.
- **Code actions** offer `source.fixAll` formatting for dirty documents,
  `source.organizeImports` for a leading block of `use` lines (sorted and
  deduplicated), a `quickfix` for fixable style diagnostics, and a `quickfix`
  that inserts a missing closing `}`. All return full-document edits.
- UTF-16 positions, including Arabic and other non-ASCII text.

Imports that escape the project root (`..`, absolute paths) are ignored, and
import resolution is capped at 16 levels with cycle detection. Other semantic
quick fixes beyond the missing-`}` insertion remain future work.

## Neovim

Neovim 0.8+ has a built-in LSP client:

```lua
vim.api.nvim_create_autocmd("FileType", {
  pattern = "coal",
  callback = function()
    vim.lsp.start({
      name = "charcoal",
      cmd = { "charcoal", "lsp" },
      root_dir = vim.fn.getcwd(),
    })
  end,
})
```

Install the syntax files from `editors/nvim` first.

## VS Code

Use any generic LSP client extension and register `charcoal lsp` for the
`charcoal` language. The bundled extension in `editors/vscode` provides syntax
highlighting only; it does not start a language client.

## Sublime Text

With the LSP package installed, add to `LSP.sublime-settings`:

```json
{
  "clients": {
    "charcoal": {
      "command": ["charcoal", "lsp"],
      "selector": "source.charcoal"
    }
  }
}
```

## Protocol notes

- `initialize` advertises `textDocumentSync: 1` (full), completion,
  definition, hover, references, rename, document formatting, semantic tokens
  and code actions (formatting and import organization).
- Messages are framed with `Content-Length`; the server rejects frames larger
  than 16 MiB.
- `shutdown` then `exit` terminates the process with status `0`.
