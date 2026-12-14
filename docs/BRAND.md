# CharCoal brand

CharCoal is a programming language. The IDE, compiler, package manager and
debugger are tools around the language, not the language itself. Brand material
must say **CharCoal**, never a version number, and must not call the product a
studio.

## Approved mark

The approved logo is a monochrome, faceted charcoal shard whose negative space
forms a **C**. The wordmark is **CharCoal** in a heavy geometric sans. Keep the
mark monochrome; the ember orange is a UI action accent, not part of the logo.

Production assets:

- `ide/public/logo.svg` — square icon for the favicon and light backgrounds.
- `ide/public/logo-light.svg` — transparent light-facet icon for dark UI.
- `ide/public/logo-wordmark.svg` — horizontal lockup for light backgrounds.
- `ide/public/logo-wordmark-dark.svg` — horizontal lockup for dark backgrounds.

Do not stretch, recolor, outline, add glow to, or rotate the mark. Keep clear
space around it equal to at least half the height of the icon. The C opening must
stay visible at 16 px.

## Logo prompt

The prompt below is retained for future variants. The approved mark above is the
source of truth.

Copy this into an image model:

> Design a premium logo for **CharCoal**, a complete programming language. The
> mark must read as a language, not as an app, an editor or a code studio.
>
> Symbol: a compact, faceted charcoal shard whose inner negative space forms a
> spark and subtly suggests the letter **C**. Two precise angle-bracket strokes
> can frame the shard like a syntax token, but the brackets must not look like a
> generic code icon. The shape should stay legible at 16 px and work as a
> favicon.
>
> Wordmark: the exact text **CharCoal**, one word, capital **C** and capital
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

> No text other than **CharCoal**. No “3.0”, “v3”, “Studio”, “IDE”, “app”,
> “beta”, or version numbers. No second word. No Arabic lettering in the logo.
> No gradients across the whole mark, no neon glow, no bevel, no chrome, no
> detailed texture, no stock-code imagery, no terminal window, no computer.

## Short variant

> Minimal vector logo for the **CharCoal** programming language: a monochrome,
> faceted charcoal shard whose negative space forms a **C**. Graphite
> `#0B0B0C`, faceted grays, and ash `#F4F1EA`. Flat, geometric, premium,
> readable at 16 px. Only the word **CharCoal**. No version number, no
> “Studio”, no app icon, no laptop.

## Usage rules

- Write **CharCoal** with that capitalization in prose and UI.
- Say “the CharCoal language” for the language and “CharCoal IDE” for the editor.
- Do not put a version number in the logo, app title, or hero headline.
- Keep the icon and wordmark separable; the icon must work without text.
- Keep the logo monochrome: graphite facets on black, or ash/white on dark
  surfaces. Ember is a UI action accent only.
- Use the supplied horizontal lockup when the wordmark is needed; use the square
  icon when space is tight.

## Text and terminal surfaces

The approved mark is monochrome, but text UIs need a font-independent lockup.
`crates/charcoal-cli/assets/charcoal-logo.txt` holds the **Braille wordmark**
(`CHARCOAL`, 6 rows by 71 columns) rendered from a 5x7 grid. It is reused by:

- `charcoal repl` / `charcoal tui` (large header at >=90x32, `:logo`).
- `charcoal-ide` welcome screen and About modal (`ide/src/assets/`).
- `editors/vscode` logo webview and README (`editors/vscode/charcoal-logo.txt`).
- `editors/vscode-oss/branding/charcoal-logo.txt`.

Rules for the text lockup:

- Render it in monospace with `direction: ltr`, preserving every space; never
  re-wrap it. Use the ember accent for color, not the facets.
- Keep it at or below ~72 columns so it fits an 80-column terminal; hide it
  below 760px in the IDE.
- It is a wordmark, not the icon: do not use it as a favicon or app icon. Use
  `charcoal-256.png` / `charcoal.ico` / `charcoal.icns` for those.
- `examples/ascii_logo` is a demo of the same rendering idea for arbitrary
  images; it is not part of the brand system.
