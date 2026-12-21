# Deploy the docs and playground

Live at <https://yk445kauod-coder.github.io/cortex/> (playground at
`/playground/`). Pages is enabled with **Build and deployment → GitHub Actions**.

The static site lives in `docs/`: the landing page, the WebAssembly playground
and the documentation. `docs/.nojekyll` keeps GitHub Pages from running Jekyll
over the playground's generated files.

## One-time setup

Pages is already enabled for this repository. To recreate it elsewhere:

1. Open **Settings → Pages** in the repository.
2. Under **Build and deployment**, choose **GitHub Actions**.
3. Run the **Pages** workflow manually, or push a change under `docs/`.

The workflow is `.github/workflows/pages.yml`. It rebuilds the WebAssembly
runtime from the commit being deployed, copies it over
`docs/playground/cortex.wasm`, uploads `docs/` and deploys it to
`https://yk445kauod-coder.github.io/cortex/`. Nothing else is built: the site is
static.

## Playground assets

`docs/playground/cortex.wasm` is a release build of `cortex-wasm` with the
`cortex_run_source` entry point. Pages rebuilds it on every deploy, so the
committed copy only matters for local previews. Refresh it after VM, compiler
or stdlib changes:

```bash
rustup target add wasm32-unknown-unknown
bash scripts/build-wasm-runtime.sh
cp crates/cortex-web/assets/cortex_wasm.wasm docs/playground/cortex.wasm
```

The browser loads the module from the same directory, so the site works from
any static host, including GitHub Pages, Netlify or `python3 -m http.server`.

## Verify locally

```bash
python3 -m http.server 12000 --directory docs
```

Open `http://localhost:12000/` for the landing page and
`http://localhost:12000/playground/` for the playground.
