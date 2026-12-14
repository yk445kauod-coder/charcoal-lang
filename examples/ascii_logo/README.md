# ASCII-LOGO

Render a PNG or JPG image as text art with CharCoal. All conversion logic
lives in `main.coal`; `ascii-logo` is a one-line launcher that forwards
arguments.

## Usage

```bash
./ascii-logo logo.png --width 80
./ascii-logo logo.png --braille --width 40
./ascii-logo logo.png --blocks --invert --slogan "CharCoal"
./ascii-logo logo.jpg --width 60 --out logo.txt
```

If `charcoal` is not on `PATH`, set `CHARCOAL_BIN=/path/to/charcoal`.

Run without the launcher (note the `--`, which stops CharCoal's own flags from
intercepting program flags such as `--version`):

```bash
charcoal run main.coal -- logo.png --width 80
```

## Options

| Option | Meaning |
| --- | --- |
| `--width N` | output width in characters, 10..400 (default 80) |
| `--aspect F` | vertical aspect factor (default 0.5) |
| `--chars S` | custom ASCII ramp, light to dark |
| `--blocks` | Unicode blocks (`░▒▓█`) |
| `--braille` | Unicode Braille, 2x4 dots per cell |
| `--threshold N` | Braille/blocks threshold 0..255 (default 128) |
| `--invert` | invert the image |
| `--slogan S` | append a slogan line |
| `--out FILE` | write the result to a file instead of stdout |
| `--help`, `--version` | print help / version and exit |

User errors (bad option, missing or unreadable input) exit with status 2.

## How the modes differ

- **ASCII** uses one character per cell. A 80-column render is 80x~40 cells,
  so it carries the least detail but works in every terminal and font.
- **Blocks** uses five density levels (` `, `░`, `▒`, `▓`, `█`) per cell.
- **Braille** packs 2x4 dots into one character cell, so it is 8x denser than
  ASCII at the same width. At 80 columns it samples a 160x160 dot grid; at 240
  columns it samples 480x480. Blank Braille cells are written as spaces, never
  as U+2800, so the output stays clean in editors and diffs.

Terminal width is the practical limit: keep `--width` at or below your
terminal's column count. Above ~240 columns many fonts render Braille unevenly.

## Sample images

- `logo.png` is transparent; alpha is composited over white, so it reads as a
  light-background logo. Use `--invert` for a dark terminal.
- `logo.jpg` has no alpha (the transparent area is black), so it reads as a
  dark-background logo; `--invert` flips it.

## Building a standalone launcher

```bash
charcoal build main.coal --emit exe -o ascii-logo-bin
./ascii-logo-bin logo.png --width 80
```

The bundle forwards its own command-line arguments, so no `--` is needed for a
standalone build.
