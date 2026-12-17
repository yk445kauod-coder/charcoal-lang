# Standard library

Cortex installs its core natives into every VM. Package functions are
ordinary Cortex modules loaded with `use`; the bundled catalog is available
through `cortex pkg list`, `cortex pkg search` and `cortex pkg info`.

All collection and text natives enforce a 1,000,000-item collection limit and a
64 MiB text limit. Violations raise `CTX301` instead of exhausting memory.

## Core values

| Function | Description |
| --- | --- |
| `len(value)` | Length of a string, list or dictionary |
| `str(value)` | Text form of any value |
| `int(value)` | Convert a number or numeric string to an integer |
| `float(value)` | Convert a number or numeric string to a float |
| `bool(value)` | Convert to a boolean |
| `type(value)` | Runtime type name |
| `print(value)` | Write a value without a trailing newline |
| `assert(condition)` | Raise `CTX306` when the condition is false |
| `assert_eq(left, right)` | Raise `CTX306` when the values differ |
| `read_line()` | Read one line from stdin; `null` at end of input |

`show value` is the statement form of printing with a newline.

## Numbers and math

| Function | Description |
| --- | --- |
| `abs`, `sign` | Absolute value and sign |
| `min`, `max` | Two-argument minimum and maximum |
| `range(start, end)` | Integer range list |
| `range_step(start, end, step)` | Range with a step |
| `sqrt`, `cbrt` | Square and cube roots |
| `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2` | Trigonometry |
| `log`, `log10`, `exp` | Logarithms and exponential |
| `floor`, `ceil`, `round` | Rounding |
| `pi`, `e` | Constants |
| `hypot`, `deg`, `rad` | Distance and angle conversion |
| `clamp_num`, `lerp` | Clamp and linear interpolation |
| `random`, `random_int` | Floating and integer randomness |
| `gcd`, `lcm` | Integer arithmetic; `i64::MIN` is rejected |
| `is_prime`, `factorial`, `fib` | Number helpers |

## Bit operations

| Function | Description |
| --- | --- |
| `bit_and`, `bit_or`, `bit_xor`, `bit_not` | Integer bit operations |
| `shift_left`, `shift_right` | Shifts with counts restricted to `0..=63` |

## Text

| Function | Description |
| --- | --- |
| `upper`, `lower` | Change case |
| `trim` | Remove surrounding whitespace |
| `capitalize`, `title` | Word capitalization |
| `camel`, `snake`, `kebab`, `slug` | Identifier and URL styles (camelCase-aware) |
| `starts_with`, `ends_with` | Prefix and suffix tests |
| `repeat`, `repeat_text(text, count)` | Repeat text; count 0..=1,000,000, result ≤64 MiB (also `text * count`) |
| `replace_literal(text, from, to)` | Literal replacement; an empty `from` returns the text unchanged |
| `ord`, `chr` | Code point conversion |
| `char_at`, `char_code_at`, `code_point_count` | Character access |
| `display_width(text)` | Terminal columns: wide/emoji = 2, combining marks = 0, ZWJ/VS16 clusters = 2 |
| `grapheme_count(text)` | User-perceived characters (grapheme clusters) |
| `is_digit`, `is_alpha`, `is_space` | Character-class tests |
| `strip_prefix`, `strip_suffix` | Remove a prefix or suffix |
| `pad_left`, `pad_right` | Pad to a width with an optional fill |
| `count_text`, `reverse_text` | Count or reverse |
| `lines`, `words` | Split into lists; `lines` treats U+2028/U+2029 as breaks and strips a leading BOM |
| `format(template, values)` | Replace `{}` placeholders from a list |
| `matches(text, pattern)` | Regex test |
| `find(text, pattern)` | First regex match |
| `replace(text, pattern, replacement)` | Regex replacement |

## Lists

| Function | Description |
| --- | --- |
| `push(list, value)` | Append in place (amortized O(1)); returns the same list |
| `pop(list)` | Remove the last item in place; returns the same list |
| `first`, `last` | First or last item, or `null` |
| `concat(left, right)` | Concatenate two lists |
| `slice(list, start, end)` | Sub-list |
| `reverse(list)` | Reversed copy |
| `sort`, `sort_desc` | Sorted copy |
| `sort_by(list, comparator)` | Stable sort using `comparator(a, b)`; returns a copy |
| `top_k(list, count, comparator)` | Highest `count` items by comparator |
| `items(dict)` | List of `[key, value]` pairs in insertion order |
| `contains(list, value)` | Membership test |
| `index_of(list, value)` | Index or `-1` |
| `join(list, separator)` | Join text items |
| `split(text, separator)` | Split text into a list |
| `chars(text)` | List of characters |
| `unique`, `set_union`, `set_intersect`, `set_diff` | Set-style helpers |
| `zip`, `enumerate` | Pair or index items |
| `flatten` | Flatten one level |
| `take`, `drop` | Prefix and suffix slices |
| `chunk(list, size)` | Split into fixed-size chunks |
| `sum_list`, `min_list`, `max_list` | Numeric aggregates |
| `repeat_list(value, count)` | Repeat a value into a list |

Lists are reference values: `push`, `pop` and indexed assignment are visible
through every alias of the same list.

## Dictionaries

| Function | Description |
| --- | --- |
| `keys`, `values` | Key and value lists |
| `has_key(dict, key)` | Membership test |
| `get(dict, key, fallback)` | Lookup with a fallback |

Dictionary index assignment (`dict[key] = value`) mutates the dictionary.

## Encoding and serialization

| Function | Description |
| --- | --- |
| `hex_encode`, `hex_decode` | Hexadecimal |
| `base64_encode`, `base64_decode` | Base64 |
| `url_encode`, `url_decode` | URL escaping |
| `html_escape`, `html_unescape` | HTML entities |
| `json_escape`, `json_unescape` | JSON string escaping |
| `json_parse`, `json_stringify` | JSON values |
| `json_string(text)` | In the `json` package (`use json`): quoted JSON string |

## Time

| Function | Description |
| --- | --- |
| `now_ms` | Milliseconds since the Unix epoch |
| `now_s` | Seconds since the Unix epoch |

**LIMITATION:** on wasm32 `now_ms()` and `now_s()` return `0`; the browser has
no system clock. Measure elapsed time from the host instead.

On wasm32 the host queues input lines with `cortex_push_input`; `read_line()`
and `input` consume them in order.

## Canvas and graphics

The canvas is a real 2D surface: shapes are anti-aliased, text is shaped
(Arabic included) and images are decoded/edited with the `image` crate.

| Functions | Purpose |
| --- | --- |
| `canvas_new`, `canvas_width`, `canvas_height` | Surface lifecycle |
| `canvas_clear`, `canvas_pixel`, `canvas_get` | Pixels |
| `canvas_line`, `canvas_rect`, `canvas_fill_rect`, `canvas_circle`, `canvas_fill_circle`, `canvas_ellipse`, `canvas_round_rect`, `canvas_polygon` | Shapes |
| `canvas_text`, `canvas_text_width`, `canvas_text_height` | Shaped text |
| `canvas_push`, `canvas_pop`, `canvas_translate`, `canvas_scale`, `canvas_rotate` | Transforms |
| `canvas_path_begin`, `canvas_move_to`, `canvas_line_to`, `canvas_quad_to`, `canvas_cubic_to`, `canvas_path_close`, `canvas_fill`, `canvas_stroke` | Paths |
| `canvas_image_load`, `canvas_image_from_base64`, `canvas_image_draw`, `canvas_image_draw_scaled`, `canvas_image_width`, `canvas_image_height`, `canvas_image_save`, `canvas_image_get`, `canvas_image_set`, `canvas_image_resize`, `canvas_image_grayscale`, `canvas_image_blur`, `canvas_image_crop` | Images |
| `canvas_present`, `canvas_window_open`, `canvas_key_down`, `canvas_key_pressed`, `canvas_mouse_x`, `canvas_mouse_y`, `canvas_mouse_down`, `canvas_mouse_wheel` | Window and input |

See [Canvas and graphics](CANVAS.md).

## Host I/O

| Function | Returns | Notes |
| --- | --- | --- |
| `read_file(path)` | string | UTF-8 contents; `CTX311` on failure |
| `write_file(path, text)` | null | Creates or overwrites; `CTX311` |
| `append_file(path, text)` | null | Creates or appends; `CTX311` |
| `file_exists(path)` | bool | Existing file or directory |
| `read_dir(path)` | list | Sorted entry names, dotfiles included; `CTX311` |
| `stat(path)` | dict | `kind` (`file`/`dir`/`symlink`/`other`), `size` bytes, `mtime` seconds; `CTX311` |
| `env(name)` | string or null | Environment variable |
| `args()` | list | Program arguments after the source file |
| `argv0()` | string or null | Invocation path (argv[0]) |
| `process_name()` | string or null | Basename of argv[0] without `.exe`; symlink aliases like `cowthink` are visible |
| `sleep(seconds)` | null | Blocks natively; no-op in the browser |

See [Host I/O](HOST_IO.md).

## Packages

The catalog contains 36 packages. Inspect them with:

```bash
cortex pkg list
cortex pkg search text
cortex pkg info text_basic
```

After `cortex pkg install NAME`, import the package by name:

```cortex
use text_basic
```

See [MODULES_AND_PACKAGES.md](MODULES_AND_PACKAGES.md) for version rules,
lockfiles and import resolution.
