# Cortex brand

Cortex is a programming language. The IDE, compiler, package manager and
debugger are tools around the language, not the language itself. Brand material
must say **Cortex**, never a version number, and must not call the product a
studio.

## Approved mark

The approved logo is a monochrome, faceted cortex shard whose negative space
forms a **C**. The wordmark is **Cortex** in a heavy geometric sans. Keep the
mark monochrome; the ember orange is a UI action accent, not part of the logo.

`brand/` is the single source of truth for the identity. The web IDE, packaging
scripts and future native shell read from it instead of inventing their own
colours or icons.

| Path | Purpose |
| --- | --- |
| `brand/tokens.json` | Colour tokens shared by every front end |
| `brand/logo-mark.svg` | Square mark, used for the title bar, favicon and app icon |
| `brand/logo-lockup.svg` | Mark plus the Latin and Arabic wordmarks |
| `brand/logo-ar.svg` | Arabic-only wordmark «كورتكس» |
| `brand/logo-mono.svg` | One-colour mark for docs and the About dialog |
| `brand/splash.svg` | One-screen splash: mark, `Cortex`, «كورتكس» |
| `brand/about.json` | Product name, Arabic name, tagline, licence and repository |
| `brand/icons/` | `icon.ico`, `icon.icns`, PNGs 16–1024, `splash.png` |

The older web-only copies remain in `ide/public/` for compatibility:

- `logo.svg` — square icon for the favicon and light backgrounds.
- `logo-light.svg` — transparent light-facet icon for dark UI.
- `logo-wordmark.svg` — horizontal lockup for light backgrounds.
- `logo-wordmark-dark.svg` — horizontal lockup for dark backgrounds.

Do not stretch, recolor, outline, add glow to, or rotate the mark. Keep clear
space around it equal to at least half the height of the icon. The C opening must
stay visible at 16 px.

## Colour tokens

`brand/tokens.json` uses camelCase keys. The generator converts them to CSS
custom properties (`emberStrong` → `--ember-strong`, `surface2` → `--surface-2`):

```bash
npm --prefix ide run brand:css     # rewrite the block in ide/src/index.css
npm --prefix ide run brand:check   # CI: fail when the CSS drifts
```

The web IDE keeps `ide/src/index.css` between the `brand:tokens:start` and
`brand:tokens:end` markers. Edit the JSON, run the generator, never edit the
generated block by hand. The native editor will load the same JSON.

Tokens beyond the original ember palette cover selection, current line, gutter,
minimap, diff add/remove, breakpoints, error/warning squiggles and the focus
ring.

## Icons and splash

`scripts/generate-brand-icons.py` rasterises the mark and splash. It needs
`cairosvg` and `Pillow`; the generated files are checked in, so CI does not
need either package.

```bash
python3 -m pip install cairosvg pillow
python3 scripts/generate-brand-icons.py
```

`scripts/package-ide.sh` copies `brand/` into every release archive. Every
binary icon has its SVG source next to it, and no committed asset is larger
than 200 KB.

## Typography

- UI: `IBM Plex Sans Arabic`, then `Segoe UI`, `Tahoma`, sans-serif.
- Code: `JetBrains Mono`, `Fira Code`, `Cascadia Code`, monospace.
- Panel titles: 13–15 px, weight 600. Body: 12–13 px, weight 400.
- Code: 14 px, line height 22 px.

Arabic-capable fonts come first so mixed Arabic/Latin lines do not fall back to
a Latin-only face.

## RTL rules

Mirror layout, padding, margins, arrows and progress direction. Do **not**
mirror code, file paths, URLs, numbers, terminal output or the logo. Icons that
mean “next” follow the reading direction; media transport controls do not.
`direction: rtl` belongs on the document and panel containers, not on code
editors.

## Logo usage

- Keep clear space equal to the mark's inner stroke on every side.
- Minimum sizes: mark 16 px, lockup 96 px wide.
- Do not add gradients, shadows, outlines or text inside the mark.
- The monochrome variant uses `currentColor`; set the surrounding text colour.
- The Arabic wordmark is a separate variant, not part of the mark.

## Logo prompt

The prompt below is retained for future variants. The approved mark above is the
source of truth.

Copy this into an image model:

> Design a premium logo for **Cortex**, a complete programming language. The
> mark must read as a language, not as an app, an editor or a code studio.
>
> Symbol: a compact, faceted cortex shard whose inner negative space forms a
> spark and subtly suggests the letter **C**. Two precise angle-bracket strokes
> can frame the shard like a syntax token, but the brackets must not look like a
> generic code icon. The shape should stay legible at 16 px and work as a
> favicon.
>
> Wordmark: the exact text **Cortex**, one word, capital **C** and capital
> **C** only. Use a confident geometric sans-serif with a slightly warm,
> editorial character. Keep the wordmark separate from the symbol so the icon
> can be used alone.
>
> Palette: graphite near-black `#0B0B0C`, faceted grays from `#1B1B1D` to
> `#4A4A4E`, and warm ash `#F4F1EA`. The logo itself is monochrome; do not use
> rainbow colors.
>
> Style: flat vector, precise geometry, high contrast, subtle depth only through
> one soft shadow. Modern, technical, calm, memorable. No photorealism, no 3D
> render, no mascot, no laptop, no code screenshot, no speech bubble, no flame
> clipart, no generic curly braces.
>
> Deliver: primary horizontal lockup, square icon, monochrome icon, and a
> light-background and dark-background version. Vector-first, clean edges,
> generous padding.

## Negative prompt

> No text other than **Cortex** in the mark. No “3.0”, “v3”, “Studio”, “IDE”,
> “app”, “beta”, or version numbers. No second word. No Arabic lettering inside
> the mark; Arabic appears only in the separate «كورتكس» wordmark. No gradients
> across the whole mark, no neon glow, no bevel, no chrome, no detailed texture,
> no stock-code imagery, no terminal window, no computer.

## Short variant

> Minimal vector logo for the **Cortex** programming language: a monochrome,
> faceted cortex shard whose negative space forms a **C**. Graphite
> `#0B0B0C`, faceted grays, and ash `#F4F1EA`. Flat, geometric, premium,
> readable at 16 px. Only the word **Cortex**. No version number, no
> “Studio”, no app icon, no laptop.

## Usage rules

- Write **Cortex** with that capitalization in prose and UI.
- Say “the Cortex language” for the language and “Cortex IDE” for the editor.
- Do not put a version number in the logo, app title, or hero headline.
- Keep the icon and wordmark separable; the icon must work without text.
- Keep the logo monochrome: graphite facets on black, or ash/white on dark
  surfaces. Ember is a UI action accent only.
- Use the supplied horizontal lockup when the wordmark is needed; use the square
  icon when space is tight.

## Text and terminal surfaces

The approved mark is monochrome, but text UIs need a font-independent lockup.
`crates/cortex-cli/assets/cortex-logo.txt` holds the **Braille wordmark**
(`CORTEX`, 6 rows by 71 columns) rendered from a 5x7 grid. It is reused by:

- `cortex repl` / `cortex tui` (large header at >=90x32, `:logo`).
- `cortex-ide` welcome screen and About modal (`ide/src/assets/`).
- `editors/vscode` logo webview and README (`editors/vscode/cortex-logo.txt`).
- `editors/vscode-oss/branding/cortex-logo.txt`.

Rules for the text lockup:

- Render it in monospace with `direction: ltr`, preserving every space; never
  re-wrap it. Use the ember accent for color, not the facets.
- Keep it at or below ~72 columns so it fits an 80-column terminal; hide it
  below 760px in the IDE.
- It is a wordmark, not the icon: do not use it as a favicon or app icon. Use
  `brand/icons/icon-256.png` / `icon.ico` / `icon.icns` for those.
- `examples/ascii_logo` is a demo of the same rendering idea for arbitrary
  images; it is not part of the brand system.
