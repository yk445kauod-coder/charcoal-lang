const enc = new TextEncoder();
const dec = new TextDecoder();
const source = document.getElementById('source');
const output = document.getElementById('output');
const status = document.getElementById('status');
const app = document.getElementById('app');
const appWrap = document.getElementById('app-wrap');
const screen = document.getElementById('screen');

let exports = null;
let memory = null;
let currentExample = 'hello';

const examples = {
  hello: { file: 'hello.cortex', title: 'Hello World' },
  fizzbuzz: { file: 'fizzbuzz.cortex', title: 'FizzBuzz' },
  collections: { file: 'collections.cortex', title: 'Lists & dicts' },
  classes: { file: 'classes.cortex', title: 'Classes' },
  arabic: { file: 'arabic.cortex', title: 'Arabic text' },
  fetch: { file: 'fetch.cortex', title: 'API fetch' },
  chart: { file: 'chart.cortex', title: 'Chart' },
};

function str(pointer, length) {
  return dec.decode(new Uint8Array(memory.buffer, pointer, length));
}

function alloc(text) {
  const bytes = enc.encode(text);
  const pointer = exports.cortex_alloc(bytes.length);
  new Uint8Array(memory.buffer, pointer, bytes.length).set(bytes);
  return [pointer, bytes.length];
}

function setStatus(text, kind = '') {
  status.textContent = text;
  status.className = `status ${kind}`;
}

function setOutput(text, failed) {
  output.textContent = text;
  if (failed) {
    setStatus('Error', 'error');
  } else {
    setStatus('Done', 'ok');
  }
}

function fail(message) {
  setOutput(message, true);
}

function canvas() {
  if (!exports) return;
  const width = exports.cortex_canvas_width();
  const height = exports.cortex_canvas_height();
  if (!width || !height) {
    screen.hidden = true;
    return;
  }
  const pixels = new Uint8ClampedArray(
    memory.buffer,
    exports.cortex_canvas_ptr(),
    exports.cortex_canvas_len(),
  ).slice();
  screen.width = width;
  screen.height = height;
  screen.hidden = false;
  screen.getContext('2d').putImageData(new ImageData(pixels, width, height), 0, 0);
}

function dispatch(name, payload) {
  if (!exports) return;
  const [hp, hl] = alloc(name);
  const [pp, pl] = alloc(payload || '');
  const code = exports.cortex_dispatch(hp, hl, pp, pl);
  exports.cortex_dealloc(hp, hl);
  exports.cortex_dealloc(pp, pl);
  const text = str(exports.cortex_output_ptr(), exports.cortex_output_len());
  if (text) output.textContent = text;
  if (code) setStatus('Handler error', 'error');
  canvas();
}

function bind(root) {
  root.querySelectorAll('[data-cortex-on]').forEach((element) => {
    const spec = element.getAttribute('data-cortex-on') || '';
    const split = spec.indexOf(':');
    if (split < 0) return;
    const type = spec.slice(0, split).trim();
    const handler = spec.slice(split + 1).trim();
    element.addEventListener(type, (event) => {
      if (type === 'submit') {
        event.preventDefault();
        const data = {};
        new FormData(element).forEach((value, key) => { data[key] = value; });
        dispatch(handler, JSON.stringify(data));
      } else if (type === 'input' || type === 'change') {
        dispatch(handler, JSON.stringify({ name: element.name, value: element.value }));
      } else if (type === 'keydown') {
        if (event.key === 'Enter') {
          dispatch(handler, JSON.stringify({ name: element.name, value: element.value }));
        }
      } else {
        dispatch(handler, JSON.stringify({ id: element.id }));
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
  js_web_render(pointer, length) {
    app.innerHTML = str(pointer, length);
    appWrap.hidden = false;
    bind(app);
  },
  js_web_title(pointer, length) {
    document.title = str(pointer, length);
  },
  js_web_css(pointer, length) {
    let style = document.getElementById('cortex-page-css');
    if (!style) {
      style = document.createElement('style');
      style.id = 'cortex-page-css';
      document.head.appendChild(style);
    }
    style.textContent = str(pointer, length);
  },
  js_web_route(out, capacity) {
    const route = location.hash.replace(/^#/, '') || '/';
    const bytes = enc.encode(route);
    if (bytes.length > capacity) return 0;
    new Uint8Array(memory.buffer, out, bytes.length).set(bytes);
    return bytes.length;
  },
  js_web_storage_get(keyPointer, keyLength, out, capacity) {
    const value = localStorage.getItem(str(keyPointer, keyLength));
    if (value === null) return -1;
    const bytes = enc.encode(value);
    if (bytes.length > capacity) return bytes.length;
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
        if (!response.ok) throw new Error(`HTTP ${response.status} ${response.statusText}`);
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
    const init = {
      method,
      headers,
      mode: 'cors',
      credentials: 'same-origin',
      signal: controller.signal,
    };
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

function run() {
  if (!exports) {
    fail('The WebAssembly runtime is still loading.');
    return;
  }
  appWrap.hidden = true;
  app.innerHTML = '';
  screen.hidden = true;
  output.textContent = '';
  setStatus('Running…');
  const [pointer, length] = alloc(source.value);
  const code = exports.cortex_run_source(pointer, length);
  exports.cortex_dealloc(pointer, length);
  const text = str(exports.cortex_output_ptr(), exports.cortex_output_len());
  setOutput(text, Boolean(code));
  canvas();
}

async function loadExample(name) {
  const entry = examples[name] || examples.hello;
  currentExample = name;
  document.querySelectorAll('.example').forEach((button) => {
    button.classList.toggle('active', button.dataset.example === name);
  });
  const response = await fetch(`examples/${entry.file}`);
  source.value = await response.text();
  run();
  const url = new URL(location.href);
  url.searchParams.set('example', name);
  history.replaceState(null, '', url);
}

document.querySelectorAll('.example').forEach((button) => {
  button.addEventListener('click', () => loadExample(button.dataset.example));
});
document.getElementById('run').addEventListener('click', run);
document.getElementById('clear').addEventListener('click', () => {
  output.textContent = '';
  app.innerHTML = '';
  appWrap.hidden = true;
  screen.hidden = true;
  setStatus('Ready');
  source.focus();
});
source.addEventListener('keydown', (event) => {
  if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
    event.preventDefault();
    run();
  }
  if (event.key === 'Tab') {
    event.preventDefault();
    const start = source.selectionStart;
    const end = source.selectionEnd;
    source.setRangeText('  ', start, end, 'end');
  }
});

async function boot() {
  try {
    const response = await fetch('cortex.wasm');
    if (!response.ok) throw new Error(`cannot load cortex.wasm (${response.status})`);
    const imports = { env };
    let instance;
    if (WebAssembly.instantiateStreaming) {
      ({ instance } = await WebAssembly.instantiateStreaming(response, imports));
    } else {
      const bytes = await response.arrayBuffer();
      ({ instance } = await WebAssembly.instantiate(bytes, imports));
    }
    exports = instance.exports;
    memory = exports.memory;
    const requested = new URLSearchParams(location.search).get('example');
    await loadExample(examples[requested] ? requested : 'hello');
  } catch (error) {
    fail(`Could not start the Cortex runtime.\n${error}`);
  }
}

boot();
