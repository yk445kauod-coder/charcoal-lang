# Canvas and graphics

CharCoal draws into an RGBA framebuffer with ten native functions. The
language owns the drawing; the host displays the result.

## API

| Function | Arguments | Description |
| --- | --- | --- |
| `canvas_new(width, height)` | 2 | Create the framebuffer (1..=4096 per side, at most 64 MiB). |
| `canvas_width()` | 0 | Current width, or 0. |
| `canvas_height()` | 0 | Current height, or 0. |
| `canvas_clear(r, g, b, a)` | 4 | Fill every pixel. |
| `canvas_pixel(x, y, r, g, b, a)` | 6 | Set one pixel. |
| `canvas_get(x, y)` | 2 | `[r, g, b, a]`, or `null` outside the canvas. |
| `canvas_line(x1, y1, x2, y2, r, g, b, a)` | 8 | Line. |
| `canvas_rect(x, y, w, h, r, g, b, a)` | 8 | Rectangle outline. |
| `canvas_fill_rect(x, y, w, h, r, g, b, a)` | 8 | Filled rectangle. |
| `canvas_circle(cx, cy, radius, r, g, b, a)` | 7 | Circle outline. |

Colors are integers 0-255 (clamped). Out-of-bounds draws are ignored, so a
program can draw beyond the edge without a runtime error. One canvas lives in
the VM; calling `canvas_new` again replaces it.

## Web

The `web` build target writes `index.html`, `charcoal.wasm` and `app.coalc`.
After `charcoal_run` the page reads `charcoal_canvas_width` and
`charcoal_canvas_height`; when they are non-zero it copies
`charcoal_canvas_ptr`/`charcoal_canvas_len` into an `ImageData` and draws it
into `<canvas>`. Text output is hidden while a canvas exists.

The WASM exports are:

- `charcoal_canvas_ptr() -> *const u8` (RGBA bytes)
- `charcoal_canvas_len() -> usize`
- `charcoal_canvas_width() -> u32`
- `charcoal_canvas_height() -> u32`

`charcoal_push_input(ptr, len)` queues a line for `read_line()`/`input`, so
browser programs can be interactive as well as graphical.

## Native

The framebuffer lives in the VM (`charcoal_vm::Canvas`). `charcoal run`
executes the program and prints the text output; a native window host
(`egui`/`minifb`) is planned in the v3 host-import design. The canvas API is
host-agnostic: a native host reads the same framebuffer.

## Example

```coal
set width to 200
set height to 150
canvas_new(width, height)
for y in range(0, height) {
  for x in range(0, width) {
    ...
    canvas_pixel(x, y, r, g, b, 255)
  }
}
```

`examples/gui_mandelbrot.coal` renders the Mandelbrot set. Run it natively
(`charcoal run examples/gui_mandelbrot.coal`) or build the `web` target and
open `index.html`.

## Limits

- 4096 pixels per side.
- 64 MiB framebuffer.
- One canvas per VM.
