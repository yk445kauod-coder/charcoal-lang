//! Web target: the HTML page shell, its metadata and the WASM runtime bundle.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const WASM_RUNTIME: &[u8] = include_bytes!("../assets/cortex_wasm.wasm");

pub struct WebMeta {
    pub title: String,
    pub description: String,
    pub lang: String,
    pub dir: String,
    pub theme_color: String,
    pub background: String,
}

impl WebMeta {
    pub fn from_title(title: &str) -> Self {
        Self {
            title: title.to_string(),
            description: format!("{title} — تطبيق Cortex يعمل داخل المتصفح."),
            lang: "ar".into(),
            dir: "rtl".into(),
            theme_color: "#b45309".into(),
            background: "#faf7f2".into(),
        }
    }

    pub fn from_project(root: &Path, title: &str) -> Self {
        let mut meta = Self::from_title(title);
        let Ok(text) = fs::read_to_string(root.join("web.toml")) else {
            return meta;
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim().trim_matches('"').to_string();
            match key.trim() {
                "title" => meta.title = value,
                "description" => meta.description = value,
                "lang" => meta.lang = value,
                "dir" => meta.dir = value,
                "theme_color" => meta.theme_color = value,
                "background" => meta.background = value,
                _ => {}
            }
        }
        meta
    }
}

const WEB_TEMPLATE: &str = r#"<!doctype html>
<html lang="{{LANG}}" dir="{{DIR}}">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src *; object-src 'none'; base-uri 'none'; form-action 'self'">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{{TITLE}}</title>
<meta name="description" content="{{DESCRIPTION}}">
<meta name="theme-color" content="{{THEME}}">
<meta property="og:title" content="{{TITLE}}">
<meta property="og:description" content="{{DESCRIPTION}}">
<meta property="og:type" content="website">
<style>
:root { color-scheme: light dark; --bg: {{BACKGROUND}}; --ink: #1c1917; --muted: #78716c; --accent: {{THEME}}; --card: #ffffff; --line: #e7e5e4; }
@media (prefers-color-scheme: dark) { :root { --bg: #0f0e0d; --ink: #f5f5f4; --muted: #a8a29e; --card: #1c1917; --line: #292524; } }
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; }
body { background: var(--bg); color: var(--ink); font: 16px/1.65 system-ui, "Segoe UI", Tahoma, "Noto Sans Arabic", "Helvetica Neue", Arial, sans-serif; -webkit-font-smoothing: antialiased; }
#app { min-height: 100vh; }
#app img { max-width: 100%; height: auto; display: block; }
a { color: inherit; }
button, input, select, textarea { font: inherit; }
:focus-visible { outline: 3px solid var(--accent); outline-offset: 2px; }
.loading { display: grid; place-items: center; min-height: 60vh; color: var(--muted); }
#error { margin: 24px auto; max-width: 760px; padding: 16px; border: 1px solid #fca5a5; background: #fef2f2; color: #991b1b; border-radius: 12px; white-space: pre-wrap; }
#screen { display: block; max-width: 100%; height: auto; margin: 0 auto; image-rendering: auto; }
</style>
<style id="app-css"></style>
</head>
<body>
<div id="app" aria-live="polite"><div class="loading">جارٍ التحميل…</div></div>
<canvas id="screen" hidden></canvas>
<div id="error" role="alert" hidden></div>
<script>
const enc = new TextEncoder();
const dec = new TextDecoder();
const app = document.getElementById('app');
const screen = document.getElementById('screen');
const errorBox = document.getElementById('error');
let exports = null;
let memory = null;

function str(pointer, length) {
  return dec.decode(new Uint8Array(memory.buffer, pointer, length));
}
function alloc(text) {
  const bytes = enc.encode(text);
  const pointer = exports.cortex_alloc(bytes.length);
  new Uint8Array(memory.buffer, pointer, bytes.length).set(bytes);
  return [pointer, bytes.length];
}
function canvas() {
  if (!exports) return;
  const width = exports.cortex_canvas_width();
  const height = exports.cortex_canvas_height();
  if (!width || !height) { screen.hidden = true; return; }
  const pixels = new Uint8ClampedArray(memory.buffer, exports.cortex_canvas_ptr(), exports.cortex_canvas_len()).slice();
  screen.width = width;
  screen.height = height;
  screen.hidden = false;
  screen.getContext('2d').putImageData(new ImageData(pixels, width, height), 0, 0);
}
function output() {
  if (!exports) return;
  const text = str(exports.cortex_output_ptr(), exports.cortex_output_len());
  if (text) console.log(text);
}
function fail(message) {
  errorBox.hidden = false;
  errorBox.textContent = message;
}
function dispatch(name, payload) {
  if (!exports) return;
  const [hp, hl] = alloc(name);
  const [pp, pl] = alloc(payload || '');
  const status = exports.cortex_dispatch(hp, hl, pp, pl);
  exports.cortex_dealloc(hp, hl);
  exports.cortex_dealloc(pp, pl);
  if (status) {
    const detail = str(exports.cortex_output_ptr(), exports.cortex_output_len());
    console.error('event handler failed:', name, detail);
    fail('تعذر تنفيذ المعالج: ' + name + (detail ? '\n' + detail : ''));
  }
  canvas();
  output();
}
function bind(root) {
  root.querySelectorAll('[data-cortex-on]').forEach((el) => {
    const spec = el.getAttribute('data-cortex-on') || '';
    const index = spec.indexOf(':');
    if (index < 0) return;
    const type = spec.slice(0, index).trim();
    const handler = spec.slice(index + 1).trim();
    el.addEventListener(type, (event) => {
      if (type === 'submit') {
        event.preventDefault();
        const data = {};
        new FormData(el).forEach((value, key) => { data[key] = value; });
        dispatch(handler, JSON.stringify(data));
      } else if (type === 'input' || type === 'change') {
        dispatch(handler, JSON.stringify({ name: el.name, value: el.value }));
      } else if (type === 'keydown') {
        if (event.key === 'Enter') dispatch(handler, JSON.stringify({ name: el.name, value: el.value }));
      } else {
        dispatch(handler, JSON.stringify({ id: el.id }));
      }
    });
  });
}
const env = {
  js_random_bytes(out, cap) {
    if (!globalThis.crypto || !crypto.getRandomValues) return 0;
    let offset = 0;
    while (offset < cap) {
      const size = Math.min(cap - offset, 65536);
      crypto.getRandomValues(new Uint8Array(memory.buffer, out + offset, size));
      offset += size;
    }
    return cap;
  },
  js_web_render(pointer, length) { app.innerHTML = str(pointer, length); bind(app); },
  js_web_title(pointer, length) { document.title = str(pointer, length); },
  js_web_css(pointer, length) { document.getElementById('app-css').textContent = str(pointer, length); },
  js_web_route(out, cap) {
    const route = location.hash.replace(/^#/, '') || '/';
    const bytes = enc.encode(route);
    if (bytes.length > cap) return 0;
    new Uint8Array(memory.buffer, out, bytes.length).set(bytes);
    return bytes.length;
  },
  js_web_storage_get(keyPointer, keyLength, out, cap) {
    const value = localStorage.getItem(str(keyPointer, keyLength));
    if (value === null) return -1;
    const bytes = enc.encode(value);
    if (bytes.length > cap) return bytes.length;
    new Uint8Array(memory.buffer, out, bytes.length).set(bytes);
    return bytes.length;
  },
  js_web_storage_set(keyPointer, keyLength, valuePointer, valueLength) {
    localStorage.setItem(str(keyPointer, keyLength), str(valuePointer, valueLength));
  },
  js_web_fetch(urlPointer, urlLength, okPointer, okLength, errPointer, errLength) {
    const raw = str(urlPointer, urlLength);
    const ok = str(okPointer, okLength);
    const err = str(errPointer, errLength) || ok;
    let url;
    try {
      url = new URL(raw, document.baseURI).href;
    } catch (error) {
      dispatch(err, JSON.stringify({ error: 'invalid URL', url: raw }));
      return;
    }
    fetch(url, { mode: 'cors', credentials: 'same-origin' })
      .then((response) => {
        if (!response.ok) throw new Error('HTTP ' + response.status + ' ' + response.statusText);
        return response.text();
      })
      .then((text) => dispatch(ok, text))
      .catch((error) => dispatch(err, JSON.stringify({ error: String(error), url })));
  },
  js_web_request(methodPointer, methodLength, urlPointer, urlLength,
                 headersPointer, headersLength, bodyPointer, bodyLength,
                 timeoutMs, okPointer, okLength, errPointer, errLength) {
    const method = str(methodPointer, methodLength).toUpperCase();
    const raw = str(urlPointer, urlLength);
    const ok = str(okPointer, okLength);
    const err = str(errPointer, errLength) || ok;
    let headers = {};
    try {
      headers = JSON.parse(str(headersPointer, headersLength) || '{}');
    } catch (error) {
      dispatch(err, JSON.stringify({ error: 'invalid headers JSON', url: raw }));
      return;
    }
    const body = str(bodyPointer, bodyLength);
    let url;
    try {
      url = new URL(raw, document.baseURI).href;
    } catch (error) {
      dispatch(err, JSON.stringify({ error: 'invalid URL', url: raw }));
      return;
    }
    const controller = new AbortController();
    const timer = timeoutMs > 0 ? setTimeout(() => controller.abort(), timeoutMs) : 0;
    const init = { method, headers, mode: 'cors', credentials: 'same-origin', signal: controller.signal };
    if (method !== 'GET' && method !== 'HEAD' && body.length > 0) init.body = body;
    fetch(url, init)
      .then(async (response) => {
        if (timer) clearTimeout(timer);
        const text = await response.text();
        const responseHeaders = {};
        response.headers.forEach((value, key) => { responseHeaders[key] = value; });
        dispatch(ok, JSON.stringify({
          status: response.status,
          statusText: response.statusText,
          headers: responseHeaders,
          body: text,
        }));
      })
      .catch((error) => {
        if (timer) clearTimeout(timer);
        dispatch(err, JSON.stringify({
          error: String(error),
          url,
          aborted: error.name === 'AbortError',
        }));
      });
  },
};
window.addEventListener('hashchange', () => dispatch('__route__', location.hash.replace(/^#/, '') || '/'));
async function boot() {
  try {
    const [wasm, bytecode] = await Promise.all([
      fetch('cortex.wasm').then((response) => response.arrayBuffer()),
      fetch('app.cortexc').then((response) => response.arrayBuffer()),
    ]);
    const { instance } = await WebAssembly.instantiate(wasm, { env });
    exports = instance.exports;
    memory = exports.memory;
    const bytes = new Uint8Array(bytecode);
    const pointer = exports.cortex_alloc(bytes.length);
    new Uint8Array(memory.buffer, pointer, bytes.length).set(bytes);
    const status = exports.cortex_run(pointer, bytes.length);
    exports.cortex_dealloc(pointer, bytes.length);
    if (status !== 0) {
      const detail = str(exports.cortex_output_ptr(), exports.cortex_output_len());
      app.innerHTML = '';
      fail(detail || 'تعذر تشغيل التطبيق.');
    }
    canvas();
    output();
  } catch (error) {
    fail('تعذر تشغيل التطبيق: ' + error);
  }
}
boot();
</script>
</body>
</html>
"#;

pub fn web_index(meta: &WebMeta) -> String {
    let title = html_escape(&meta.title);
    let description = html_escape(&meta.description);
    let mut html = WEB_TEMPLATE.to_string();
    for (placeholder, value) in [
        ("{{LANG}}", meta.lang.as_str()),
        ("{{DIR}}", meta.dir.as_str()),
        ("{{TITLE}}", title.as_str()),
        ("{{DESCRIPTION}}", description.as_str()),
        ("{{THEME}}", meta.theme_color.as_str()),
        ("{{BACKGROUND}}", meta.background.as_str()),
    ] {
        html = html.replace(placeholder, value);
    }
    html
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Writes `index.html`, `cortex.wasm` and `app.cortexc` into `out`.
pub fn write_web(out: &Path, meta: &WebMeta, bytecode: &[u8]) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(out)?;
    let wasm = out.join("cortex.wasm");
    let app = out.join("app.cortexc");
    let html = out.join("index.html");
    fs::write(&wasm, WASM_RUNTIME)?;
    fs::write(&app, bytecode)?;
    fs::write(&html, web_index(meta))?;
    Ok(vec![html, wasm, app])
}

#[cfg(test)]
mod tests {
    use super::{WebMeta, web_index, write_web};

    #[test]
    fn index_has_semantics_and_event_hooks() {
        let meta = WebMeta {
            title: "T".into(),
            description: "D".into(),
            lang: "en".into(),
            dir: "ltr".into(),
            theme_color: "#000".into(),
            background: "#fff".into(),
        };
        let html = web_index(&meta);
        assert!(html.contains("<html lang=\"en\" dir=\"ltr\">"));
        assert!(html.contains("<meta name=\"description\" content=\"D\">"));
        assert!(html.contains("Content-Security-Policy"));
        assert!(html.contains("wasm-unsafe-eval"));
        assert!(html.contains("data-cortex-on"));
        assert!(html.contains("cortex_dispatch"));
        assert!(!html.contains("pixelated"));
    }

    #[test]
    fn index_wires_fetch_success_and_error_handlers() {
        let html = web_index(&WebMeta::from_title("T"));
        assert!(html.contains("js_random_bytes(out, cap)"));
        assert!(html.contains("crypto.getRandomValues"));
        assert!(html.contains(
            "js_web_fetch(urlPointer, urlLength, okPointer, okLength, errPointer, errLength)"
        ));
        assert!(html.contains("new URL(raw, document.baseURI)"));
        assert!(html.contains("mode: 'cors'"));
        assert!(html.contains("credentials: 'same-origin'"));
        assert!(html.contains("if (!response.ok) throw new Error('HTTP '"));
        assert!(html.contains("dispatch(err, JSON.stringify({ error:"));
        assert!(html.contains("js_web_request(methodPointer, methodLength"));
        assert!(html.contains("new AbortController()"));
        assert!(html.contains("status: response.status"));
        assert!(html.contains("aborted: error.name === 'AbortError'"));
    }

    #[test]
    fn index_surfaces_runtime_failures() {
        let html = web_index(&WebMeta::from_title("T"));
        assert!(html.contains("if (status !== 0)"));
        assert!(html.contains("app.innerHTML = '';"));
        assert!(html.contains("fail(detail || "));
    }

    #[test]
    fn write_web_outputs_three_files() {
        let dir = tempfile::tempdir().unwrap();
        let files = write_web(dir.path(), &WebMeta::from_title("Demo"), b"bytecode").unwrap();
        assert_eq!(files.len(), 3);
        assert!(dir.path().join("index.html").is_file());
        assert!(dir.path().join("cortex.wasm").is_file());
        assert_eq!(
            std::fs::read(dir.path().join("app.cortexc")).unwrap(),
            b"bytecode"
        );
    }
}
