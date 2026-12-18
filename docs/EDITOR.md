# cortex-editor

Pure editor core for the native RS Code shell. It has no window, input,
network or filesystem code: it takes text, cursors and theme tokens and
produces a `Frame` that `cortex-graphics` renders. `cortex code FILE` opens the
core headlessly and prints a summary; `cortex code FILE --png out.png [--wrap]`
writes the rendered frame.

| Module | Responsibility |
| --- | --- |
| `buffer` | Rope-backed text buffer, character offsets, line/column mapping |
| `undo` | Branching undo tree with typing coalescing |
| `cursor` | Multi-cursor, grapheme movement, bidi visual movement, occurrences |
| `highlight` | Per-line token cache from `cortex-syntax`; editing line N re-lexes only N |
| `view` | Theme tokens, soft wrap, gutter, selections, diagnostics, breakpoints and frames |

## Tests

```bash
cargo test -p cortex-editor
UPDATE_GOLDEN=1 cargo test -p cortex-editor --test golden_frames
```

`tests/golden/*.png` are checked in. The golden test allows a 0.5% pixel
difference to absorb antialiasing changes. Frames request the bundled DejaVu
Sans by name, so macOS and Windows do not substitute a system font. The 11
scenarios include plain text, selection, multi-cursor, RTL, mixed bidi, soft
wrap, breakpoints, error and warning squiggles, scrolling and a clipped long
line. The suite also covers 10,000 undo round-trips, grapheme backspace,
RTL/LTR/mixed bidi movement, occurrence selection, the 1M-line open and
1,000-character typing budgets, and the per-line re-lex counter, plus 60
frames of scrolling a 1M-line file.

## Dependency rule

`cargo tree -p cortex-editor` must stay free of `winit`, HTTP clients and
runtime windowing crates. `cortex-graphics` is pure CPU rendering (tiny-skia +
cosmic-text) and is the only drawing dependency.
