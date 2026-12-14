# Migration notes

## 2.0.0 → 2.1.0 / 3.0.x: removed packages

2.0.0 curated the catalog from 106 packages to 36 unique ones (now 38 with
`chart` and `ui`). 67 generated clones and two empty stubs (`std`, `http`)
were removed. If a project still depends on a removed name, `charcoal pkg
update` fails with `package '<name>' has no bundled source`. Replace it with
the current package, or install from a registry with `charcoal pkg install
<name> --registry <url>`.

| Removed | Use instead |
| --- | --- |
| `web_headers`, `web_http` | `web_url` |
| `robot_pid` | `robot_kinematics` or the `robotics` package |
| `game_score` | `game_grid` |
| `std`, `http` (empty stubs) | the built-in natives |

## 3.0.0: real graphics engine

The canvas is backed by `charcoal-graphics` (tiny-skia, cosmic-text, image):

- shapes and paths are anti-aliased, so `canvas_line`/`canvas_circle` may
  return partially covered pixels instead of exact colors;
- text is shaped; `canvas_text` joins Arabic and returns the advance width;
- images load from files or base64 and can be drawn, edited and saved;
- `Vm::canvas()` returns an owned `Canvas` snapshot; embedders that need the
  engine use `Vm::graphics()`;
- `charcoal run --window FILE` opens a native window (minifb) with keyboard
  and mouse input; headless runs still execute one frame.

## 3.0.1: template and tooling fixes

- Templates no longer reference removed packages.
- `charcoal doctor` verifies `charcoal.toml` dependencies.
- `charcoal pkg install` with no names installs the manifest dependencies.
- Behavior tests compare exactly (numbers within 1e-6).
- `repeat`/`repeat_text` enforce `0..=1,000,000` and report `CHC301`.
- `replace_literal` treats an empty `from` as a no-op.
- `file_exists` is true for directories as well as files.
