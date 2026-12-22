# The Cortex web target

Cortex programs ship as real websites. `cortex build main.cortex --emit web`
writes three files into `dist/web/` (or the `--output DIR` you pass):

| File | Purpose |
| --- | --- |
| `index.html` | The page shell: semantic HTML, the CSS hook, the WASM loader, the event bridge. |
| `cortex.wasm` | The Cortex runtime (VM + stdlib). |
| `app.cortexc` | Your compiled program. |

Serve the folder from any static server:

```bash
cortex build main.cortex --emit web
python3 -m http.server -d dist/web 8080
```

There is no canvas fallback: pages are DOM and CSS.

`web_render`, `web_title`, `web_css`, `web_route`, `web_storage_get`,
`web_storage_set`, `web_fetch`, `web_post` and `web_request` exist only in the
web target. Running a program that calls one with plain `cortex run` fails with
`CTX302` and says to build with `cortex build --emit web`; it does not silently
do nothing. `html_escape` and the other pure helpers work on every target.

## Rendering HTML

`web_render(html)` replaces the contents of the page mount point:

```cortex
func page {
  return "<h1>Hello</h1><p>This is real HTML.</p>"
}

web_render(page())
```

`web_css(css)` installs a stylesheet, `web_title(text)` sets `document.title`,
and `html_escape(text)` escapes text before you interpolate it into HTML.

## Events

Mark any element with `data-cortex-on` and name a Cortex function:

```cortex
func page {
  return "<button data-cortex-on='click:greet'>Click me</button>"
}

func greet payload {
  web_render("<p>You clicked it.</p>")
}

web_render(page())
```

`data-cortex-on="submit:save"` on a `<form>` sends the form fields as JSON;
`click`, `input`, `change` and `keydown` work too. Handlers receive the payload:

```cortex
func save form {
  data = json_parse(form)
  web_storage_set("name", data["name"])
  web_render("<p>Saved, " + html_escape(data["name"]) + ".</p>")
}
```

## Routing

`web_route()` returns the current hash path without `#` (`#/menu` → `/menu`).
Export `__route__(path)` to receive navigation:

```cortex
func __route__ path {
  render(path)
}

render(web_route())
```

## Storage and HTTP

- `web_storage_set(key, value)` / `web_storage_get(key)` — `localStorage`.
- `web_fetch(url, on_success)` — `GET`; calls `on_success(text)` for a 2xx
  response. For backward compatibility this two-argument form also receives
  failures.
- `web_fetch(url, on_success, on_error)` — calls `on_error(json)` for network or
  CORS failures and for non-2xx statuses, e.g.
  `{"error":"HTTP 404 Not Found","url":"https://..."}`. The success handler only
  runs for 2xx responses.
- `web_post(url, body, on_success[, on_error])` — `POST` with a text body.
- `web_request(method, url, headers_json, body, timeout_ms, on_success[, on_error])`
  — generic HTTP request. `method` is `GET`, `POST`, `PUT`, `PATCH`, `DELETE` or
  `HEAD`; `headers_json` is a JSON object string; `timeout_ms` is `0` for the
  browser default or a positive abort timeout.

`web_post` and `web_request` call the success handler with a JSON response:

```json
{"status":200,"statusText":"OK","headers":{"content-type":"application/json"},"body":"..."}
```

Non-2xx responses still reach the success handler so callers can inspect
`status`; network, CORS and timeout failures reach the error handler with
`{"error":"...","url":"...","aborted":true|false}`. `web_fetch` keeps its
text-body/2xx-only behaviour for compatibility.

Relative URLs resolve against the page, so `web_fetch("data.json", ...)` works
when the file sits next to `index.html`.

Handlers are **string function names**, not function values:

```cortex
web_fetch("data.json", "got", "fail")
web_post("/api/items", "{\"name\":\"cow\"}", "got", "fail")
web_request("PUT", "/api/items/1", "{\"content-type\":\"application/json\"}",
  "{\"name\":\"cow\"}", 2000, "got", "fail")
```

Passing `got`/`fail` raises `CTX302` (`web_fetch expects strings`); the same
applies to `web_post`, `web_request`, `web_render`, `web_title`, `web_css` and
`web_storage_*`.

### XSS and HTML

`web_render` inserts the string as raw HTML by design. Do not interpolate
untrusted API or user data directly; escape it first:

```cortex
web_render("<p>" + html_escape(untrusted) + "</p>")
```

`html_escape` encodes `&`, `<`, `>`, `"` and `'`, including script tags,
`onerror` attributes and Unicode text. Treat any string from `web_fetch`,
`web_post` or `web_request` as untrusted.

The browser playground adds defence in depth: it strips script-capable tags,
`on*` handlers and `javascript:` URLs from `web_render` output, ships a strict
Content-Security-Policy, and loads `#s=` share links into the editor without
running them. The user must press Run. These guards protect the playground
origin; they do not make `web_render` a sanitizer for your own pages.

### CORS

CORS is enforced by the browser, not by the URL scheme; switching an API from
`https` to `http` does not bypass it. The API must send
`Access-Control-Allow-Origin` (and handle preflight for non-simple requests),
or the page must call a same-origin proxy. A proxy must allowlist upstream
origins and paths; never deploy an open proxy. Without either, the error
handler receives `TypeError: Failed to fetch`.

Runtime errors are shown in the page's `#error` box instead of leaving the page
on its loading state, and the same applies to a failing event handler.

## Page metadata

A project may include `web.toml` next to `cortex.toml`:

```toml
title = "EMBER & OAK"
description = "A wood-fired restaurant in Cairo."
lang = "en"
dir = "ltr"
theme_color = "#c2410c"
background = "#f7f1e6"
```

`lang`/`dir` drive RTL/LTR layout; `theme_color`/`background` style the browser
chrome. Without a project the title comes from the file name, and programs can
still call `web_title`.

## Example

`examples/site/` is a complete restaurant site: navigation, a menu grid, a
reservation form with validation, contact links, hash routing and localStorage.

## Limits

- The runtime is ~5 MB; `wasm-opt` and a smaller stdlib are future work.
- Rendering is client-side: crawlers see the shell, not the rendered HTML.
- Images and fonts are plain HTML/CSS; there is no asset pipeline yet.
