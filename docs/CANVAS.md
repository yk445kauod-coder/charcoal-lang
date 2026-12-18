# Canvas, graphics and UI

Cortex draws into a real 2D surface backed by `cortex-graphics`:
anti-aliased paths (`tiny-skia`), shaped text with Arabic support
(`cosmic-text`) and PNG/JPEG images (`image`). The host displays the surface:
the browser blits it into `<canvas>`, and `cortex run --window` opens a native
window with keyboard and mouse input.

## Lifecycle and pixels

| Function | Description |
| --- | --- |
| `canvas_new(width, height)` | Create the surface (1..=4096 per side, at most 64 MiB). |
| `canvas_width()` / `canvas_height()` | Current size, or 0. |
| `canvas_clear(r, g, b, a)` | Fill every pixel. |
| `canvas_pixel(x, y, r, g, b, a)` / `canvas_get(x, y)` | Set/read one pixel. |

Colors are integers 0-255 (clamped), or one text argument wherever four
integers are expected: `"#rgb"`, `"#rrggbb"`, `"#rrggbbaa"`, or a name
(`"red"`, `"green"`, `"blue"`, `"yellow"`, `"white"`, `"black"`,
`"transparent"`, and the other CSS basics). `color_hex("#ff000080")` returns
`[255, 0, 0, 128]` when a program wants to convert once and keep the fast
integer path. One surface lives in the VM; calling `canvas_new` again replaces
it.

## Shapes (anti-aliased)

`canvas_line(x1, y1, x2, y2, r, g, b, a)`,
`canvas_rect(x, y, w, h, r, g, b, a)`, `canvas_fill_rect(...)`,
`canvas_circle(cx, cy, radius, ...)`, `canvas_fill_circle(...)`,
`canvas_ellipse(cx, cy, rx, ry, ...)`,
`canvas_round_rect(x, y, w, h, radius, ...)` and
`canvas_polygon(points, r, g, b, a)` where `points` is `[[x, y], ...]`.

## Text

`canvas_text(text, x, y, size, r, g, b, a)` returns the advance width;
`canvas_text_width(text, size)` and `canvas_text_height(text, size)` measure
without drawing. Text is shaped, so Arabic joins and reads right-to-left.

## Transforms

`canvas_push()`, `canvas_pop()`, `canvas_translate(dx, dy)`,
`canvas_scale(sx, sy)` and `canvas_rotate(degrees)`.

## Paths

`canvas_path_begin()`, `canvas_move_to(x, y)`, `canvas_line_to(x, y)`,
`canvas_quad_to(cx, cy, x, y)`, `canvas_cubic_to(c1x, c1y, c2x, c2y, x, y)`,
`canvas_path_close()`, then `canvas_fill(r, g, b, a)` or
`canvas_stroke(width, r, g, b, a)`.

## Images

`canvas_image_load(path)` and `canvas_image_from_base64(text)` return an id
(or `-1` on failure); `canvas_image_draw(id, x, y)` and
`canvas_image_draw_scaled(id, x, y, w, h)` draw it; `canvas_image_width` /
`canvas_image_height` query it; `canvas_image_save(id, path)` writes it;
`canvas_image_get` / `canvas_image_set` edit pixels; `canvas_image_resize`,
`canvas_image_grayscale`, `canvas_image_blur(id, sigma)` and
`canvas_image_crop(id, x, y, w, h)` return a new id.

## Window and input

`canvas_present()` presents the frame and returns whether the window is open;
`canvas_window_open()` is the loop condition; `canvas_key_down(name)` /
`canvas_key_pressed(name)` (letters, digits, arrows, space, enter, escape,
shift, ctrl, alt, ...); `canvas_mouse_x()`, `canvas_mouse_y()`,
`canvas_mouse_down(button)` (0 left, 1 right, 2 middle) and
`canvas_mouse_wheel()`.

```bash
cortex run --window examples/ui.cortex
```

Without a window, `canvas_present()` is a no-op that returns `true` and
`canvas_window_open()` returns `false`, so a `while canvas_window_open()` loop
runs once and the browser/headless run still renders one frame.

## Packages and examples

`use chart` draws line, bar and scatter charts (`chart_line`, `chart_bar`,
`chart_scatter`, `chart_axes`, `chart_bounds`). `use ui` provides
immediate-mode widgets (`ui_panel`, `ui_label`, `ui_button`, `ui_slider`,
`ui_checkbox`). See `examples/chart.cortex` and `examples/ui.cortex`.

## Web

The `web` build target writes `index.html`, `cortex.wasm` and `app.cortexc`.
After `cortex_run` the page reads `cortex_canvas_width` / `height` and copies
`cortex_canvas_ptr` / `len` (straight RGBA) into an `ImageData`. The WASM
exports are `cortex_canvas_ptr`, `cortex_canvas_len`,
`cortex_canvas_width`, `cortex_canvas_height` and
`cortex_push_input(ptr, len)`.

## Native

The surface lives in the VM (`cortex_vm::Graphics`; `Vm::canvas()` returns an
owned `Canvas` snapshot). `cortex run --window` uses `minifb`; without a
display the window fails to open, the loop exits and the program still runs.
