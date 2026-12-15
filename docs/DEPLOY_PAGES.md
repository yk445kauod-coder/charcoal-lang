# Deploy the docs and playground

Live at <https://yk445kauod-coder.github.io/charcoal-lang/> (playground at
`/playground/`). Pages is enabled with **Build and deployment → GitHub Actions**.

The static site lives in `docs/`: the landing page, the WebAssembly playground
and the documentation. `docs/.nojekyll` keeps GitHub Pages from running Jekyll
over the playground's generated files.

## One-time setup

Pages is already enabled for this repository. To recreate it elsewhere:

1. Open **Settings → Pages** in the repository.
2. Under **Build and deployment**, choose **GitHub Actions**.
3. Run the **Pages** workflow manually, or push a change under `docs/`.

The workflow is `.github/workflows/pages.yml`. It builds nothing: the site is
already static. It uploads `docs/` and deploys it to
`https://yk445kauod-coder.github.io/charcoal-lang/`.

## Playground assets

`docs/playground/charcoal.wasm` is a release build of `charcoal-wasm` with the
`charcoal_run_source` entry point. Rebuild it after VM, compiler or stdlib
changes:

```bash
rustup target add wasm32-unknown-unknown
bash scripts/build-wasm-runtime.sh
cp crates/charcoal-web/assets/charcoal_wasm.wasm docs/playground/charcoal.wasm
```

The browser loads the module from the same directory, so the site works from
any static host, including GitHub Pages, Netlify or `python3 -m http.server`.

## Verify locally

```bash
python3 -m http.server 12000 --directory docs
```

Open `http://localhost:12000/` for the landing page and
`http://localhost:12000/playground/` for the playground.
