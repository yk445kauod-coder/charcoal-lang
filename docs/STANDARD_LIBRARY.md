# Standard library

Cortex installs its core natives into every VM. Package functions are
ordinary Cortex modules loaded with `use`; the bundled catalog is available
through `cortex pkg list`, `cortex pkg search` and `cortex pkg info`.

All collection and text natives enforce a 1,000,000-item collection limit and a
64 MiB text limit. Violations raise `CTX314` instead of exhausting memory.

## Core values

| Function | Description |
| --- | --- |
| `len(value)` | Length of a string, list or dictionary |
| `str(value)` | Text form of any value |
| `int(value)` | Convert a number or numeric string to an integer; out-of-range floats raise `CTX301` |
| `float(value)` | Convert a number or numeric string to a float |
| `bool(value)` | Convert to a boolean |
| `type(value)` | Runtime type name |
| `print(value)` | Write a value without a trailing newline; `flush()` forces buffered output out |
| `log_debug/info/warn/error(text)`, `log_set_level(level)`, `log_to_file(path)` | Timestamped stderr or file logging with a level filter |
| `assert(condition)` | Raise `CTX306` when the condition is false |
| `assert_eq(left, right)` | Raise `CTX306` when the values differ (`assert_eq failed: left != right`) |
| `read_line()` | Read one line from stdin; `null` at end of input |
| `is_tty()` | True when stdin is an interactive terminal |
| `raw_mode(enabled)` | Enter or leave raw mode (no echo, no line buffering, no signal keys); enabling it without an interactive stdin raises `CTX302` |
| `read_key([timeout_ms])` | One key name or `null`; `0` polls without waiting |
| `fake_now(millis)` | Override `now_ms`/`now_s` for tests; returns the previous override, `fake_now(null)` restores the clock |
| `at_exit(callback)` | Run `callback()` once after success, a throw, or SIGINT; hooks run in reverse order |
| `recursion_limit(n)` | Raise or lower the VM call-depth limit for this run; returns the previous limit |
| `error_code(err)`, `error_message(err)`, `error_kind(err)`, `error_data(err)`, `error_cause(err)` | `CTX` code, message, family (`ValueError`, `TypeError`, ...), thrown `data` and chained cause of a caught error |

`show value` is the statement form of printing with a newline.

## Numbers and math

| Function | Description |
| --- | --- |
| `abs`, `sign` | Absolute value and sign |
| `min`, `max` | Two-argument minimum and maximum |
| `range(end)`, `range(start, end)` | Integer range list (end exclusive) |
| `range_inclusive(start, end)` | Integer range list including `end`; used by `for ... from ... to ...` |
| `range_step(start, end, step)` | Range with a step |
| `sqrt`, `cbrt` | Square and cube roots |
| `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2` | Trigonometry |
| `log`, `log10`, `exp` | Logarithms and exponential |
| `floor`, `ceil`, `round` | Rounding; `round(x, digits)` keeps decimals; non-finite input returns a float instead of an integer |
| `to_fixed(x, digits)`, `format_number(x, digits)` | Fixed-decimal text such as `"2.50"`; `digits` is 0–15 |
| `decimal(value)`, `decimal_from_parts(minor, scale)` | Exact base-10 number from a string, number, or `minor / 10^scale` |
| `is_nan`, `is_finite`, `is_infinite` | Float state predicates; false for non-floats |
| `pi`, `e` | Constants |
| `hypot`, `deg`, `rad` | Distance and angle conversion |
| `clamp_num`, `lerp` | Clamp and linear interpolation |
| `random`, `random_int`, `seed(n)` | Floating and integer randomness; `seed(n)` makes a run reproducible |
| `normal_random(mean, std)`, `rand_matrix(rows, cols, low, high)` | Seeded normal and uniform matrix initialisers |
| `xavier_uniform(fan_in, fan_out)`, `kaiming_uniform(fan_in, fan_out)` | Standard layer initialisers returning flat row-major lists |
| `gcd`, `lcm` | Integer arithmetic; `i64::MIN` is rejected |
| `is_prime`, `factorial`, `fib` | Number helpers |
| `matmul(a, b, rows, inner, columns)` | Flat row-major matrix multiply backed by the CPU/GPU kernel layer; the kernel accumulates in float32 |
| `matmul_f64(a, b, rows, inner, columns)` | Same multiply with float64 accumulation when full precision matters |
| `transpose(matrix, rows, columns)` | Flat row-major transpose |
| `logsumexp(values, rows, columns)`, `log_softmax(values, rows, columns)` | Overflow-safe row-wise normalisers |
| `cross_entropy(logits, targets, rows, columns)`, `mse(a, b)`, `mae(a, b)`, `binary_cross_entropy(a, b)` | Loss functions returning a mean |
| `sgd_update(params, grads, lr)`, `sgd_momentum_update(params, grads, velocity, lr, momentum)`, `adam_update(params, grads, m, v, step, lr)` | Optimizer steps; momentum/Adam return `[params, state...]` |
| `lr_step(base, step, gamma, every)`, `lr_cosine(base, step, total, min_lr)`, `clip_grad_norm(grads, max_norm)` | Learning-rate schedules and gradient clipping |
| `softmax(values, rows, columns)` | Numerically stable row-wise softmax |
| `layer_norm(values, weight, bias, rows, columns[, epsilon])` | Row-wise layer normalisation |
| `rms_norm(values, weight, rows, columns[, epsilon])` | Row-wise RMS normalisation |

Tensor values are flat row-major lists; `rows * columns` must equal the list
length. `benchmarks/bench_neural.cortex` measures a 512×512 `matmul` (14
GFLOP/s and 19 ms on the reference CPU kernel at 4.2.5).

## Bit operations

| Function | Description |
| --- | --- |
| `bit_and`, `bit_or`, `bit_xor`, `bit_not` | Integer bit operations |
| `shift_left`, `shift_right` | Shifts with counts restricted to `0..=63` |

`decimal` values are exact: `decimal("0.1") + decimal("0.2") == decimal("0.3")`
is true, and `decimal("19.99") * 3` prints `59.97`. `+`, `-`, `*`, `/`, `//`,
`%`, `**`, comparisons and equality work when either operand is a decimal;
integers are treated as scale 0 and floats are converted through their shortest
decimal form. Scale is capped at 18 digits, arithmetic is checked, and overflow
or division by zero raises `CTX302`.

Division uses integer arithmetic and returns the shortest exact quotient with
up to 10 fractional digits. A quotient that does not terminate in 10 digits
(for example `1 / 3`) is rounded to 10 places, so `(1 / 3) * 3` is
`0.9999999999`, not `1`. `%` follows floor division: the remainder has the
divisor's sign, so `decimal("-1") % decimal("3") == decimal("2")` and
`(a // b) * b + (a % b) == a`. `**` requires an integer decimal exponent; use
`float(...)` for fractional powers.

`abs`, `min`, `max`, `sort`, `sort_desc`, `min_list`, `max_list`, `round`,
`floor`, `ceil`, `sqrt`, `sign` and `to_fixed` accept decimals, as do `str`,
`type` (`"decimal"`), `int`, `float` and `json_stringify`; `json_parse` still
returns a float, so wrap it with `decimal(...)` when exactness matters.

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
| `char_at`, `char_code_at`, `code_point_count` | Character access; `char_at`/`char_code_at` raise `CTX304` when the index is out of range |
| `display_width(text)` | Terminal columns: wide/emoji = 2, combining marks = 0, ZWJ/VS16 clusters = 2 |
| `grapheme_count(text)` | User-perceived characters (grapheme clusters) |
| `is_digit`, `is_alpha`, `is_space` | Character-class tests |
| `strip_prefix`, `strip_suffix` | Remove a prefix or suffix |
| `pad_left`, `pad_right` | Pad to a width with an optional fill (repeated and truncated to fit) |
| `count_text`, `reverse_text` | Count or reverse |
| `lines`, `words` | Split into lists; `lines` treats U+2028/U+2029 as breaks and strips a leading BOM |
| `format(template, values)` | Replace `{}` placeholders from a list |
| `matches(text, pattern)` | Regex test |
| `find(text, pattern)` | First regex match |
| `replace(text, pattern, replacement)` | Regex replacement |
| `text_builder_new()` / `text_builder()` | Mutable string builder; avoids O(n²) concatenation in loops |
| `text_builder_push(builder, text)` / `push_str(builder, text)` | Append text in place; returns the builder |
| `text_builder_len(builder)` / `builder_len(builder)` | Current UTF-8 byte length |
| `text_builder_finish(builder)` / `builder_text(builder)` | Return the accumulated string; later pushes start a new buffer |

## Lists

| Function | Description |
| --- | --- |
| `push(list, value)` | Append in place (amortized O(1)); returns the same list |
| `pop(list)` | Remove the last item in place; returns the same list |
| `remove_at(list, index)` | Remove and return the item at `index`; negative indexes count from the end |
| `first`, `last` | First or last item, or `null` |
| `concat(left, right)` | Concatenate two lists |
| `slice(list, start, end)` | Sub-list |
| `reverse(list)` | Reversed copy |
| `sort`, `sort_desc` | Sorted copy; strings compare by code point; floats use a total order with `NaN` after every number |
| `sort_by(list, comparator)` | Stable sort using `comparator(a, b)`; returns a copy |
| `sort_key(list, fn)` | Stable sort by `fn(element)` (a function value or its name); keys are all numbers or all strings |
| `sort_locale(list, tag[, ignore_case])` | `"ar"` uses the Arabic alphabet with hamza forms next to alef; every other tag (including `"en"`, `"en-US"` and unknown tags) uses Unicode code-point order |
| `shuffle(list)`, `shuffle_seed(list, seed)` | Uniform permutation as a new list; the seeded form is reproducible |
| `top_k(list, count, comparator)` | Highest `count` items by comparator; a comparator that sorts descending returns the largest |
| `top_k_key(list, count, fn)` | Highest `count` items by `fn(element)`, the same key convention as `sort_key` |
| `copy(value)`, `deepcopy(value)` | One-level and recursive clones of lists and dictionaries |
| `without_key(dict, key)` | Return a copy of `dict` with `key` removed (`remove_key` mutates and returns a bool) |
| `batch(items, size)`, `split_dataset(items, train_ratio)` | Minibatch chunks and a `[train, test]` split |
| `count_by(items, fn)`, `group_by(items, fn)` | Counts and grouped lists keyed by `fn(element)` |
| `chain(lists)`, `product(a, b)`, `combinations(items, k)`, `zip_longest(a, b, fill)` | itertools-style combinators |
| `items(dict)` | List of `[key, value]` pairs in insertion order |
| `contains(list, value)` | Membership test; O(n) on lists. Use a dict keyed by the value for O(1) membership |
| `index_of(list, value)` | Index or `-1` |
| `join(list, separator)` | Join text items |
| `split(text, separator)` | Split text into a list |
| `chars(text)` | List of characters |
| `unique`, `set_union`, `set_intersect`, `set_diff` | Set-style helpers; hash-based and O(n) for hashable values, with a structural fallback for lists/dicts. Results keep first-seen order and contain no duplicates |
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
| `remove_key(dict, key)` | Remove `key`; returns `true` when it existed |

Dictionary index assignment (`dict[key] = value`) mutates the dictionary.
Dictionaries keep insertion order and use a hash index above 16 entries, so
`get`, `has_key`, `remove_key` and indexed assignment are O(1) on average.

## Encoding and serialization

| Function | Description |
| --- | --- |
| `hex_encode`, `hex_decode` | Hexadecimal |
| `base64_encode`, `base64_decode` | Base64 |
| `url_encode`, `url_decode` | URL escaping |
| `html_escape`, `html_unescape` | HTML entities, including decimal and hex numeric references and `&apos;` |
| `json_escape`, `json_unescape` | JSON string escaping |
| `json_parse`, `json_stringify` | JSON values |
| `csv_parse(text[, header])`, `csv_stringify(rows[, header])` | RFC 4180 CSV; `header` switches to dicts keyed by the first row; empty fields are quoted so they round-trip. Without a header, ragged rows are padded to the widest row. With a header, short rows are padded and wider rows raise `CTX302` |
| `json_string(text)` | In the `json` package (`use json`): quoted JSON string |

## HTML

`scraper` parses HTML5 and supports CSS selectors. Input is limited to 16 MiB.
Selector syntax errors and parser failures raise `CTX316`.

| Function | Description |
| --- | --- |
| `html_select(html, selector)` | Returns `[{tag, attrs, text, html}]` for every match |
| `html_select_text(html, selector)` | Returns the text of each match |
| `html_select_attr(html, selector, attribute)` | Returns each match's attribute, or `null` when absent |
| `html_text(html)` | Returns body text with whitespace collapsed |

## Templates

`minijinja` provides Jinja-compatible templates with inheritance, includes,
macros, filters, loops, conditionals and HTML autoescaping. Templates only see
the context dictionary and files below the configured root.

| Function | Description |
| --- | --- |
| `template_render(source, context[, options])` | Render a template string. `options` accepts `autoescape` (default `true`) and `name`; `.html` names and the default name use HTML escaping |
| `template_render_file(path, context[, options])` | Render a file; respects `--sandbox` |
| `template_render_dir(root, name, context[, options])` | Render `name` below `root`; `extends`, `include` and `import` stay below the canonical root and reject `..` |
| `template_context(value)` | Round-trip a Cortex value through the JSON context representation |

Undefined values are strict errors. Template source is limited to 4 MiB and
rendered output to 16 MiB; failures raise `CTX315`.

## Time

| Function | Description |
| --- | --- |
| `now_ms` | Milliseconds since the Unix epoch |
| `now_s` | Seconds since the Unix epoch |
| `local_time(zone, epoch_s)` | Converts an epoch to a dict with `year`, `month`, `day`, `hour`, `minute`, `second`, `weekday` (Sunday = 0), `offset_minutes`, `abbreviation` and `dst` |
| `parse_time(text[, zone])`, `format_epoch(epoch, fmt)`, `time_add(epoch, s)`, `time_diff(a, b)` | Parse RFC 3339 or `YYYY-MM-DD[ HH:MM:SS]`, format UTC, and do checked epoch arithmetic (`CTX301` on overflow) |
| `format_time(zone, epoch_s, format)` | Formats an epoch in `zone` with a `strftime`-style pattern such as `%Y-%m-%d %H:%M` |

Zones come from the bundled IANA timezone database, so daylight-saving rules
such as `Africa/Cairo` are reproduced without a system configuration. An
unknown zone raises `CTX302`.

**LIMITATION:** on wasm32 `now_ms()` and `now_s()` return `0`; the browser has
no system clock. Measure elapsed time from the host instead. `local_time` and
`format_time` still convert any epoch passed by the host.

On wasm32 the host queues input lines with `cortex_push_input`; `read_line()`
and `input` consume them in order. `read_key`, `raw_mode` and `is_tty` are
available on native targets only; `is_tty()` returns `false` on wasm32 and the
other two raise `CTX302`.

`read_key` returns single characters as themselves, preserving case (`X` is
not `x`), and named keys such as
`enter`, `esc`, `tab`, `backspace`, `delete`, `insert`, `home`, `end`,
`pageup`, `pagedown`, `up`, `down`, `left`, `right` and `f1`–`f12`. Control and
Alt combinations are prefixed: `ctrl-c`, `alt-x`. The timeout is optional;
`read_key()` behaves like `read_key(0)`. Call `raw_mode(true)` first
when the key must arrive without Enter and without being echoed; restore it
with `raw_mode(false)` on every exit path.

## Canvas and graphics

The canvas is a real 2D surface: shapes are anti-aliased, text is shaped
(Arabic included) and images are decoded/edited with the `image` crate.

| Functions | Purpose |
| --- | --- |
| `canvas_new`, `canvas_width`, `canvas_height` | Surface lifecycle |
| `canvas_clear`, `canvas_pixel`, `canvas_get` | Pixels |
| `canvas_line`, `canvas_rect`, `canvas_fill_rect`, `canvas_circle`, `canvas_fill_circle`, `canvas_ellipse`, `canvas_round_rect`, `canvas_polygon` | Shapes |
| `canvas_text`, `canvas_text_width`, `canvas_text_height` | Shaped text; font size must be between 1 and 1024 |
| `canvas_push`, `canvas_pop`, `canvas_translate`, `canvas_scale`, `canvas_rotate` | Transforms |
| `canvas_path_begin`, `canvas_move_to`, `canvas_line_to`, `canvas_quad_to`, `canvas_cubic_to`, `canvas_path_close`, `canvas_fill`, `canvas_stroke` | Paths |
| `canvas_save(path)` | Write the current surface to an image file |
| `canvas_image_load`, `canvas_image_from_base64`, `canvas_image_draw`, `canvas_image_draw_scaled`, `canvas_image_width`, `canvas_image_height`, `canvas_image_save`, `canvas_image_get`, `canvas_image_set`, `canvas_image_resize`, `canvas_image_grayscale`, `canvas_image_blur`, `canvas_image_crop` | Images |
| `canvas_present`, `canvas_window_open`, `canvas_key_down`, `canvas_key_pressed`, `canvas_mouse_x`, `canvas_mouse_y`, `canvas_mouse_down`, `canvas_mouse_wheel` | Window and input |

See [Canvas and graphics](CANVAS.md).

## Host I/O

| Function | Returns | Notes |
| --- | --- | --- |
| `read_file(path)` | string | UTF-8 contents; `CTX311` on failure |
| `write_file(path, text)` | null | Creates or overwrites; `CTX311` |
| `read_bytes(path)` | list | Raw bytes as integers in `0..=255`; `CTX311`, 64 MiB cap |
| `write_bytes(path, bytes)` | null | Writes integers in `0..=255`; `CTX302` otherwise |
| `save_floats(path, values)`, `load_floats(path)` | null / list | Binary f64 checkpoint round-trip |
| `save_state(path, dict)`, `load_state(path)` | null / dict | Keyed binary checkpoint of string → number-list state |
| `append_file(path, text)` | null | Creates or appends; `CTX311` |
| `file_exists(path)` | bool | Existing file or directory |
| `read_dir(path)` | list | Sorted entry names, dotfiles included; `CTX311` |
| `stat(path)` | dict | `kind` (`file`/`dir`/`symlink`/`other`), `size` bytes, `mtime` seconds; `CTX311` |
| `env(name)` | string or null | Environment variable |
| `args()` | list | Program arguments after the source file |
| `argv0()` | string or null | Invocation path (argv[0]) |
| `process_name()` | string or null | Basename of argv[0] without `.exe`; symlink aliases like `cowthink` are visible |
| `cwd()`, `chdir(path)` | string / null | Read or change the working directory |
| `run_process(program, args)` | dict | Runs a program without a shell; returns `status`, `stdout` and `stderr` (capped at 16 MiB each); disabled under `--sandbox`, and killed at the `--timeout` deadline |
| `parse_args(argv, spec)` | dict | Parses `--name value`, `--name=value` and `-n value`; spec defaults choose the type and unknown flags are `CTX302` |
| `sleep(seconds)` | null | Blocks natively; no-op in the browser |

See [Host I/O](HOST_IO.md).

## HTTP server

`http_listen(bind, handler[, on_error][, max_requests])` starts a blocking
HTTP/1.1 server on the current thread. An options dict may be passed as the
third or fifth argument instead of `on_error`: `on_error`, `max_requests`,
`on_tick` and `on_tick_ms` are read from it. `on_tick()` runs between
connections at most once per `on_tick_ms` (default 1000), which lets a server
run periodic work without a second process. The handler receives a request
dictionary:

| Key | Type | Meaning |
| --- | --- | --- |
| `method` | string | Uppercase HTTP method |
| `path` | string | Request path without the query string |
| `query` | string | Raw query string |
| `headers` | dict | Lowercase header names to values |
| `body` | string | UTF-8 request body |

Return a string for a `200 text/plain` response, `null` for an empty `200`, or
a response dict with optional `status`, `headers` and `body` keys.

A handler error produces `500 Internal Server Error` and the server keeps
serving the next connection. Pass `on_error(message)` as the third argument to
log the failure; otherwise the server writes one line to stderr. `max_requests`
of `0` (the default) serves until the process stops. It may be passed fourth
alongside an options dict; a `max_requests` key inside the dict overrides the
positional value. The legacy `http_listen(bind, handler, max_requests)` form
still works. Empty connections (such as a port readiness probe) are ignored
and do not count toward the limit.

Limits: headers 64 KiB (`431`), body 8 MiB (`413`), malformed requests `400`,
and `Transfer-Encoding: chunked` without `Content-Length` `411`. Connections use
a 30-second read/write timeout. Binding a non-loopback address prints a warning
because the server has no authentication.

The server handles one request at a time on the VM thread: a slow handler
blocks every other connection until it returns. There is no worker pool, TLS
termination, or streaming response body. For production, put a reverse proxy
(nginx, Caddy) in front for TLS, connection limits and request timeouts, and
keep handlers short. Periodic jobs can use `on_tick`; a general cron scheduler
is not part of the standard library.

`request.path` is the raw, percent-encoded target. Do not concatenate it into a
filesystem path: `/..%2f..%2fetc/passwd` is still a traversal attempt. Decode
and validate the path, reject `..`, and resolve it under a fixed root.

```cortex
func handle request {
  try {
    if request.method == "POST" {
      return {"status": 201, "body": "posted: " + request.body}
    }
    return "Hello from Cortex!"
  } catch err {
    return {"status": 500, "body": "handler error"}
  }
}
func log_error message {
  show "http_listen: " + message
}
http_listen("127.0.0.1:8080", handle, log_error)
```

See [`examples/http/hello.cortex`](../examples/http/hello.cortex).

## HTTP client

The native runtime can make blocking HTTP/1.1 requests:

- `http_get(url)` returns the response body for a `2xx` response.
- `http_post(url, body[, content_type])` posts `body` and returns the response
  body for a `2xx` response. The default content type is
  `text/plain; charset=utf-8`.
- `http_request(method, url[, headers][, body])` returns a dictionary with
  `status` (integer), `headers` (dictionary) and `body` (string) for any status
  code. `headers` must map strings to strings. The client owns `Host`,
  `Content-Length`, `Transfer-Encoding`, `Connection`, `TE`, `Trailer`,
  `Upgrade`, `Keep-Alive` and `Proxy-*`; supplying any of them is `CTX302`.
  Repeated response headers with the same name (case-insensitive) are combined
  into one comma-separated dictionary entry.

```cortex
show http_get("http://127.0.0.1:8080/health")
response = http_request("GET", "http://127.0.0.1:8080/data")
show response.status
show response.body
```

`http://` and `https://` are both supported on native targets; HTTPS uses
rustls with the bundled webpki roots, so certificate verification is on by
default. The wasm target supports the browser's `web_fetch`/`web_request`
instead. Redirects are returned as-is and requests do not follow cookies.
Connections, reads and writes time out after 10 seconds, responses are capped
at 16 MiB, and
`http_get`/`http_post` report `CTX302` for non-`2xx` responses. Use
`http_request` when the status code matters. The client blocks the VM thread,
so it cannot call a server that is running in the same single-threaded process.

## TCP client

Raw blocking TCP sockets are available through four natives:

- `tcp_connect(host, port)` returns an opaque socket value.
- `tcp_send(socket, text)` writes the whole string and returns its byte count.
- `tcp_recv(socket[, max_bytes])` reads one chunk (default 4096 bytes) and
  returns it as a UTF-8 string. An empty string means the peer closed the
  connection.
- `tcp_close(socket)` shuts the connection down in both directions.

Connections, reads and writes time out after 10 seconds. `max_bytes` is capped
at 16 MiB, and received bytes are decoded with replacement characters when they
are not valid UTF-8. Sockets are blocking, so a Cortex program cannot serve and
call the same single-threaded process at once.

```cortex
socket = tcp_connect("127.0.0.1", 9000)
tcp_send(socket, "ping\n")
show tcp_recv(socket)
tcp_close(socket)
```

## Serialization

`serialize(value)` returns a type-tagged JSON string, and `deserialize(text)`
rebuilds the value. The format is an implementation detail; do not edit it by
hand.

```cortex
copy = deserialize(serialize({"a": [1, 2], 3: "x"}))
show copy["a"][1]
show copy[3]
```

The round trip preserves nulls, booleans, integers, floats (including NaN and
infinities), strings, lists, dictionaries with non-string keys, sets, class
instances and shared or cyclic references. Deserializing an instance looks up
its class by name in the current program, so the class must be defined.
Functions, closures, classes, methods, futures and native values cannot be
serialized. Inputs are capped at 64 MiB and nesting at 512 levels.

## Tensors

`tensor(value[, shape][, dtype])` builds a dense n-dimensional tensor from
nested lists. `dtype` is `"f64"` (default), `"f32"` or `"i64"`. Shapes must be
rectangular; `-1` in a reshape infers one dimension.

```cortex
set x to tensor([[1, 2], [3, 4]])
set y to tensor([[5, 6], [7, 8]])
show tensor_shape(x @ y)        # [2, 2]
show tensor_to_list(x + 10)     # [[11.0, 12.0], [13.0, 14.0]]
show x[0]                       # tensor(shape=[2], ...)
show x[[1, 0]]                  # 3.0
```

| Function | Description |
| --- | --- |
| `tensor(value[, shape][, dtype])` | Build a tensor from nested lists, or reshape/copy an existing tensor |
| `tensor_shape(value)` | Dimensions as a list of integers |
| `tensor_ndim(value)` | Number of axes |
| `tensor_dtype(value)` | `"bf16"`, `"f32"`, `"f64"` or `"i64"` |
| `tensor_to_list(value)` | Nested lists, with `i64` values as integers |
| `tensor_reshape(value, shape)` | Reshaped copy; one `-1` is allowed |
| `tensor_transpose(value[, axes])` | Reverse axes, or apply an explicit permutation |
| `tensor_matmul(left, right)` | Matrix/vector product; same as `left @ right` |
| `tensor_relu(value)` | Elementwise `max(0, x)` |
| `tensor_sigmoid(value)` | Logistic function |
| `tensor_tanh(value)` | Hyperbolic tangent |
| `tensor_gelu(value)` | GELU (tanh approximation) |
| `tensor_silu(value)` | `x * sigmoid(x)` |
| `tensor_max_pool2d(input[, kernel][, stride][, padding])` | Max pooling over `[H, W, C]` |
| `tensor_avg_pool2d(input[, kernel][, stride][, padding])` | Average pooling over `[H, W, C]` |
| `tensor_dropout(value, probability[, training])` | Inverted dropout with a training flag |
| `tensor_masked_fill(value, mask, fill)` | Replace positions where `mask` is non-zero |
| `tensor_one_hot(indices, classes)` | Build a `[N, classes]` one-hot tensor |
| `tensor_attention(q, k, v[, mask][, causal])` | Scaled dot-product attention for `[T, D]` tensors |
| `tensor_sum(value[, axis])` | Sum every element, or reduce one axis |
| `tensor_astype(value, dtype)` | Convert the stored element type |
| `tensor_get(value, indices)` | One scalar or a sub-tensor; same as `value[indices]` |
| `tensor_requires_grad(value)` | Whether an autograd graph is attached |
| `tensor_detach(value)` | Copy without the autograd graph |
| `tensor_grad(loss, target)` | `d(loss)/d(target)` by reverse-mode autodiff |
| `tensor_conv2d(input, weight[, bias][, stride][, padding])` | 2D convolution over `[H, W, C]` with weight `[K, K, C, O]` |

Operators `+ - * / // % **` broadcast a tensor against a number or another
tensor with NumPy rules. `@` is matrix multiplication for 1D and 2D tensors.
`t[start:end]` slices the first axis (negative bounds count from the end).
`len(t)` is the first dimension, `for row in t` yields sub-tensors (or scalars
for a 1D tensor), and `type(t)` is `"tensor"`. Shape mismatches raise `CTX302`;
out-of-range tensor indexes raise `CTX304`. Tensors are immutable: build a new
tensor instead of assigning into one.

Pass `true` as the fourth argument to `tensor(...)` to make a differentiable
leaf. Every arithmetic, matmul, `relu`, `sum`, reshape, transpose, slice and
astype operation then records a graph. `tensor_grad(loss, leaf)` returns the
gradient; calling it with tensors that were not built with `requires_grad`
raises `CTX302`.

```cortex
set x to tensor([[1, 2, 3]], null, null, true)
set w to tensor([1, 0, -1, 2, 1, 0], [3, 2], null, true)
set loss to tensor_sum(x @ w)
show tensor_to_list(tensor_grad(loss, w))   # [[1, 1], [2, 2], [3, 3]]
show tensor_to_list(tensor_grad(loss, x))   # [[1, 1, 1]]
```

## Neural networks

Layers are plain lists, so they can be nested, inspected and passed to
functions without a class registry. Every parameter is a differentiable tensor
created with `requires_grad=true`.

| Function | Description |
| --- | --- |
| `nn_linear(in, out[, bias][, seed])` | Dense layer with a `[in, out]` weight and optional bias |
| `nn_relu()` | Stateless ReLU activation |
| `nn_sequential(layers)` | Apply layers in order |
| `nn_layer_norm(dim[, eps])` | Normalize the last axis, then scale and shift |
| `nn_embedding(rows, dims[, seed])` | Lookup table; forward accepts a list or integer tensor of indices |
| `nn_conv2d(in, out, kernel[, stride][, padding][, seed])` | 2D convolution over `[H, W, C]` input |
| `nn_attention(dim[, seed])` | Single-head self-attention over `[seq, dim]` |
| `nn_forward(layer, x)` | Apply one layer or a whole sequence to a tensor |
| `nn_parameters(layer)` | Flat list of trainable tensors in update order |
| `nn_named_parameters(layer)` | Dict of dotted names → tensors (`0.weight`, `q_proj.bias`, …) in the same order |
| `nn_apply_grad(layer, grads, lr)` | One in-place SGD step; `grads` must match `nn_parameters` |
| `nn_apply_adamw(layer, grads, state, step, lr[, beta1, beta2, eps, weight_decay])` | In-place decoupled AdamW step; `state` holds the `m`/`v` moments; `step` must be a positive integer (1-based) |
| `nn_apply_momentum(layer, grads, state, lr, momentum)` | In-place momentum SGD; `state` holds the `buf` velocity |
| `nn_parameters_to_lists(layer)` / `nn_parameters_from_lists(layer, entries)` | Serialise/restore parameters as `{shape, dtype, data}` records |
| `nn_optimizer_to_lists(state)` / `nn_optimizer_from_lists(mapping)` | Serialise/restore optimizer moments as nested lists; a non-list entry fails with `CTX302` naming the key instead of being skipped |
| `nn_optimizer(kind, lr[, beta1, beta2, eps, weight_decay, momentum])` | Builds an optimizer dict for `adamw`, `momentum` or `sgd` |
| `nn_optimizer_step(optimizer, layer, grads)` | One in-place step; increments the optimizer `step` |
| `nn_optimizer_state_dict(optimizer)` | JSON-friendly snapshot of hyperparameters, `step` and moments |
| `nn_optimizer_load_state_dict(optimizer, snapshot)` | Restores a snapshot into an existing optimizer |
| `nn_train(layer)` / `nn_eval(layer)` | Set the training flag recursively |

```cortex
set model to nn_sequential([nn_linear(2, 8, true, 1), nn_relu(), nn_linear(8, 1, true, 2)])
set x to tensor([[0, 0], [0, 1], [1, 0], [1, 1]])
set y to tensor([[0], [1], [1], [0]])
set loss to tensor_sum((nn_forward(model, x) - y) * (nn_forward(model, x) - y))
set grads to []
for p in nn_parameters(model) {
  push(grads, tensor_grad(loss, p))
}
nn_apply_grad(model, grads, 0.1)
```

`nn_apply_grad` replaces each parameter with a detached leaf, so the next
forward pass starts a fresh graph. Calling it with fewer gradients than
parameters raises `CTX302`.

`nn_apply_adamw` and `nn_apply_momentum` keep their moments in the dictionary
passed as `state`: start with `{}` and reuse the same dictionary across steps to
resume a run. A missing key is initialised to zeros, but a stored `m`/`v`/`buf`
list whose length or tensor shapes do not match the model is rejected with
`CTX302` instead of being silently zeroed, so a checkpoint from a different
model fails loudly. Both replace each parameter with a detached leaf, and both require
one gradient per `nn_parameters` entry. `nn_apply_adamw` matches `adam_update`
when `weight_decay` is `0`, and `nn_apply_momentum` matches
`sgd_momentum_update`.

```cortex
set state to {}
set step to 1
for p in nn_parameters(model) {
  push(grads, tensor_grad(loss, p))
}
nn_apply_adamw(model, grads, state, step, 0.001, 0.9, 0.999, 0.00000001, 0.01)
```

The optimizer dict bundles the hyperparameters and moments, so the training loop
only carries one value:

```cortex
set opt to nn_optimizer("adamw", 0.001, 0.9, 0.999, 0.00000001, 0.01)
for p in nn_parameters(model) {
  push(grads, tensor_grad(loss, p))
}
nn_optimizer_step(opt, model, grads)
save("optimizer.json", nn_optimizer_state_dict(opt))
```

`nn_optimizer_step` delegates to the same update code as `nn_apply_adamw` /
`nn_apply_momentum` / `nn_apply_grad`, so parity is exact. `kind` must be
`adamw`, `momentum` or `sgd`; other values raise `CTX302`.

`nn_parameters_to_lists` and `nn_optimizer_to_lists` produce plain
`{shape, dtype, data}` records that survive JSON round-trips; the matching
`_from_lists` functions rebuild the tensors and restore parameters as trainable
leaves. Saving both gives an exact-resume checkpoint: keep training, then
restore both to continue from the same step.

## Training helpers

| Function | Description |
| --- | --- |
| `no_grad(f)` | Call `f()` with graph recording disabled; the previous mode is restored |
| `grad_enabled()` | Whether graph recording is currently active |
| `lr_warmup_cosine(step, total, base_lr, warmup)` | Linear warmup followed by cosine decay |
| `loss_scale(loss, factor)` | Multiply a loss before backward |
| `loss_unscale(grads, factor)` | Divide scaled gradients before clipping |
| `tensor_clip_grad_norm(grads, max_norm)` | Scale a tensor gradient list to a global norm |
| `tensor_clip_grad_value(grads, max_value)` | Clamp every tensor gradient element |

```cortex
set lr to lr_warmup_cosine(step, 1000, 0.001, 50)
set grads to tensor_clip_grad_norm(grads, 1.0)
nn_apply_grad(model, grads, lr)
set prediction to no_grad(lambda: nn_forward(model, x))
```

`tensor_clip_grad_norm` and `tensor_clip_grad_value` return new tensors; the input list is
not mutated. `no_grad` affects the whole call, including nested functions, and
restores the previous mode even when the callback raises.

## AI runtime (optional `ai` feature)

`cortex-std` exposes these natives when built with the `ai` feature, which the
`cortex` CLI enables by default. They load the same checkpoints used by
`cortex ai`; Hugging Face causal-LM checkpoints are also supported.

| Function | Description |
| --- | --- |
| `ai_load(path)` | Load a Cortex or Hugging Face checkpoint directory; returns an `ai_model` handle |
| `ai_generate(model, prompt, max_new, temperature[, top_k, top_p, seed, repetition_penalty, no_repeat_ngram])` | Generate text |
| `ai_forward(model, token_ids)` | Last-position logits as a float list (Cortex checkpoints only) |

Model weights live outside the VM heap; the handle is traced by the GC but the
tensor allocation is owned by the model object. Call `ai_generate` with
`repetition_penalty > 1` and/or `no_repeat_ngram > 0` for small models that loop.

See [`examples/ai/generate.cortex`](../examples/ai/generate.cortex).

## Packages

The catalog contains 100 packages. Inspect them with:

```bash
cortex pkg list
cortex pkg search text
cortex pkg info text_basic
```

After `cortex pkg install NAME`, import the package by name:

```cortex
use text_basic
```

### `llm_providers`

`llm_providers` normalizes chat requests and responses for OpenAI, Mistral,
Anthropic, Cohere, Gemini and Vertex. `llm_chat(provider, api_key, model,
messages, options)` dispatches by provider and returns
`{provider, text, tool_calls, stop, usage, raw}` with usage normalized to
`input_tokens`/`output_tokens`/`total_tokens`. `base_url` in `options` points
the client at a proxy or test server. Bedrock's SigV4 flow is not included.

### `harness`

`harness` provides agent-loop primitives: JSON session files under
`.cortex/harness/sessions`, resume, token estimation and context compaction,
tool approval policies, workspace snapshots with SHA-256 manifests,
diff/rollback, a JSONL event log, and per-subagent directories. Snapshots skip
`.cortex` so harness state is not copied into itself. See
`packages/harness.cortex` for the full API.

See [MODULES_AND_PACKAGES.md](MODULES_AND_PACKAGES.md) for version rules,
lockfiles and import resolution.
