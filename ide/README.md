# CharCoal IDE

React + Monaco front end for the CharCoal language. It talks to the
`charcoal-ide` Rust server over `/api`.

## Run

```bash
# terminal 1: project server (defaults to :12001)
cargo build -p charcoal-ide
./target/debug/charcoal-ide ../examples/ide-project

# terminal 2: editor
npm install
npm run dev
```

The Vite server listens on `:12000` and proxies `/api` to `:12001`.

## Features

- Monaco editor with CharCoal highlighting and error markers
- Project file tree, create/rename/delete
- Run, check, output and problems panels
- Package catalog; installing writes `packages/<name>.coal` and updates `charcoal.toml`
- Bilingual Arabic/English UI and diagnostics
- AI assistant with OpenAI-compatible models; local explainer fallback when no key is set
- Build panel: Windows EXE, Linux, macOS app, Web Dist, WASM and Android APK project

See [Build targets](../docs/BUILD_TARGETS.md) for outputs and requirements.

`npm run build` produces the static bundle in `dist/`.
