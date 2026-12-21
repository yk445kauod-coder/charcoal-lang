#!/usr/bin/env node
// End-to-end check for the browser target: builds small Cortex apps, serves
// them over HTTP, drives them in headless Chromium over the DevTools protocol,
// and asserts that web_fetch really issues requests and reaches its handlers.
//
//   node scripts/e2e-web-fetch.mjs [--cortex target/debug/cortex]
//                                  [--chrome /path/to/chrome] [--keep]
//
// Exits 0 with a "skipped" note when no Chromium is available, so local runs
// without a browser do not fail.

import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, mkdirSync, rmSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, sep } from 'node:path';
import http from 'node:http';

const argv = process.argv.slice(2);
const arg = (name, fallback) => {
  const i = argv.indexOf(name);
  return i >= 0 ? argv[i + 1] : fallback;
};
const cortex = resolve(arg('--cortex', 'target/debug/cortex'));
const keep = argv.includes('--keep');

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function findChrome() {
  const explicit = arg('--chrome', process.env.CHROME || '');
  if (explicit) return explicit;
  for (const name of ['chromium', 'chromium-browser', 'google-chrome', 'google-chrome-stable', 'chrome']) {
    try {
      const path = execFileSync('which', [name], { encoding: 'utf8' }).trim();
      if (path) return path;
    } catch {}
  }
  return null;
}

const chrome = findChrome();
if (!chrome) {
  console.log('web_fetch e2e: skipped (no Chromium found; pass --chrome PATH)');
  process.exit(0);
}

const root = mkdtempSync(join(tmpdir(), 'cortex-web-e2e-'));
const requests = [];
const failures = [];
const results = [];

function staticServer({ cors }) {
  const server = http.createServer((req, res) => {
    const url = new URL(req.url, 'http://localhost');
    requests.push(`${req.method} ${url.pathname}`);
    const corsHeaders = cors ? { 'access-control-allow-origin': '*' } : {};
    if (req.method === 'OPTIONS') {
      res.writeHead(204, {
        ...corsHeaders,
        'access-control-allow-methods': 'GET, POST, PUT, PATCH, DELETE, OPTIONS',
        'access-control-allow-headers': 'content-type, x-test',
      });
      res.end();
      return;
    }
    if (url.pathname === '/echo') {
      let body = '';
      req.on('data', (chunk) => { body += chunk; });
      req.on('end', () => {
        res.writeHead(200, { 'content-type': 'application/json', ...corsHeaders });
        res.end(JSON.stringify({ method: req.method, body, header: req.headers['x-test'] || '' }));
      });
      return;
    }
    if (url.pathname === '/slow') {
      setTimeout(() => {
        if (!res.writableEnded) {
          res.writeHead(200, { 'content-type': 'text/plain', ...corsHeaders });
          res.end('slow');
        }
      }, 1500);
      return;
    }
    if (url.pathname === '/error') {
      res.writeHead(500, { 'content-type': 'text/plain', ...corsHeaders });
      res.end('boom');
      return;
    }
    if (url.pathname === '/proxy' && cors) {
      let target;
      try {
        target = new URL(url.searchParams.get('url'));
      } catch {
        res.writeHead(400, corsHeaders);
        res.end('bad proxy target');
        return;
      }
      if (!['127.0.0.1', 'localhost'].includes(target.hostname)) {
        res.writeHead(403, corsHeaders);
        res.end('proxy target is not allowlisted');
        return;
      }
      const upstream = http.request(
        target,
        { method: req.method, headers: { ...req.headers, host: target.host } },
        (up) => {
          res.writeHead(up.statusCode || 502, { ...up.headers, ...corsHeaders });
          up.pipe(res);
        },
      );
      upstream.on('error', () => {
        if (!res.writableEnded) {
          res.writeHead(502, corsHeaders);
          res.end('proxy error');
        }
      });
      req.pipe(upstream);
      return;
    }
    if (url.pathname === '/data.json') {
      res.writeHead(200, { 'content-type': 'application/json', ...corsHeaders });
      res.end('{"msg":"e2e-ok"}');
      return;
    }
    if (url.pathname === '/missing.json') {
      res.writeHead(404, { 'content-type': 'text/plain' });
      res.end('not found');
      return;
    }
    const path = url.pathname === '/' ? '/index.html' : decodeURIComponent(url.pathname);
    const file = resolve(root + path);
    if (!file.startsWith(root + sep)) {
      res.writeHead(403);
      res.end('forbidden');
      return;
    }
    try {
      const body = readFileSync(file);
      const ext = file.slice(file.lastIndexOf('.') + 1);
      const types = {
        html: 'text/html; charset=utf-8',
        wasm: 'application/wasm',
        json: 'application/json',
        cortexc: 'application/octet-stream',
      };
      res.writeHead(200, { 'content-type': types[ext] || 'application/octet-stream' });
      res.end(body);
    } catch {
      res.writeHead(404, { 'content-type': 'text/plain' });
      res.end('not found');
    }
  });
  return new Promise((done) => server.listen(0, '127.0.0.1', () => done(server)));
}

function build(name, source, extra = {}) {
  const dir = join(root, name);
  mkdirSync(dir, { recursive: true });
  const main = join(dir, 'main.cortex');
  writeFileSync(main, source);
  execFileSync(cortex, ['build', main, '--emit', 'web', '-o', join(dir, 'dist')], {
    stdio: 'inherit',
  });
  for (const [file, body] of Object.entries(extra)) {
    writeFileSync(join(dir, 'dist', file), body);
  }
  return `/` + [name, 'dist', 'index.html'].join('/');
}

const handlers = `
func on_ok text { web_render("<p id='out'>" + text + "</p>") }
func on_err text { web_render("<p id='out'>error:" + text + "</p>") }
`;

async function cdp(port, url, { click = false, selector = '#out' } = {}) {
  const target = await (
    await fetch(`http://127.0.0.1:${port}/json/new?${encodeURIComponent(url)}`, { method: 'PUT' })
  ).json();
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  let id = 0;
  const pending = new Map();
  const logs = [];
  const send = (method, params = {}) =>
    new Promise((ok, err) => {
      const n = ++id;
      pending.set(n, { ok, err });
      ws.send(JSON.stringify({ id: n, method, params }));
    });
  ws.addEventListener('message', (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) {
      const p = pending.get(msg.id);
      pending.delete(msg.id);
      msg.error ? p.err(msg.error) : p.ok(msg.result);
    }
    if (msg.method === 'Runtime.consoleAPICalled') {
      logs.push('console.' + msg.params.type + ': ' + msg.params.args.map((a) => a.value ?? a.description ?? '').join(' '));
    }
    if (msg.method === 'Runtime.exceptionThrown') {
      logs.push('exception: ' + (msg.params.exceptionDetails.exception?.description || msg.params.exceptionDetails.text));
    }
  });
  await new Promise((ok) => ws.addEventListener('open', ok));
  await send('Runtime.enable');
  await send('Page.enable');
  const deadline = Date.now() + 25000;
  let out = '';
  let clicked = false;
  while (Date.now() < deadline) {
    const r = await send('Runtime.evaluate', {
      expression: `(document.querySelector(${JSON.stringify(selector)}) && document.querySelector(${JSON.stringify(selector)}).textContent) || ""`,
      returnByValue: true,
    });
    out = r.result.value || '';
    if (out) break;
    if (click && !clicked) {
      const b = await send('Runtime.evaluate', {
        expression: '!!document.getElementById("b")',
        returnByValue: true,
      });
      if (b.result.value) {
        await send('Runtime.evaluate', { expression: 'document.getElementById("b").click()' });
        clicked = true;
      }
    }
    await sleep(150);
  }
  ws.close();
  return { out, logs };
}

function check(name, condition, detail) {
  if (condition) {
    results.push(`ok   ${name}`);
  } else {
    failures.push(`${name}: ${detail}`);
    results.push(`FAIL ${name}: ${detail}`);
  }
}

const asJson = (text) => {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
};

let mainServer;
let corsServer;
let blockedServer;
let browser;
try {
  mainServer = await staticServer({ cors: false });
  corsServer = await staticServer({ cors: true });
  blockedServer = await staticServer({ cors: false });
  const mainPort = mainServer.address().port;
  const corsPort = corsServer.address().port;
  const blockedPort = blockedServer.address().port;

  const routes = {
    ok: build('ok', `web_fetch("/data.json", "on_ok", "on_err")\n` + handlers),
    click:
      build('click', handlers + `func on_click id { web_fetch("/data.json", "on_ok", "on_err") }\n` +
        `web_render("<button id='b' data-cortex-on='click:on_click'>go</button>")\n`),
    missing: build('missing', `web_fetch("/missing.json", "on_ok", "on_err")\n` + handlers),
    rel: build('rel', `web_fetch("data.json", "on_ok", "on_err")\n` + handlers, {
      'data.json': '{"msg":"rel-ok"}',
    }),
    cors: build('cors', `web_fetch("http://127.0.0.1:${corsPort}/data.json", "on_ok", "on_err")\n` + handlers),
    blocked: build('blocked', `web_fetch("http://127.0.0.1:${blockedPort}/data.json", "on_ok", "on_err")\n` + handlers),
    storage: build('storage', `web_storage_set("k", "v")\nweb_render("<p id='out'>" + str(web_storage_get("k")) + "</p>")\n`),
    render: build('render', `web_render("<p id='out'>rendered</p>")\n`),
    events: build('events', `func on_click id { web_render("<p id='out'>clicked</p>") }\n` +
      `web_render("<button id='b' data-cortex-on='click:on_click'>go</button>")\n`),
    badhandler: build(
      'badhandler',
      `func got text { show text }\nfunc fail text { show text }\nweb_fetch("/data.json", got, fail)\n`,
    ),
    post: build('post', `web_post("/echo", "hello", "on_ok", "on_err")\n` + handlers),
    put: build(
      'put',
      `web_request("PUT", "/echo", "{\\"x-test\\":\\"yes\\"}", "payload", 1000, "on_ok", "on_err")\n` +
        handlers,
    ),
    del: build('del', `web_request("DELETE", "/echo", "{}", "", 1000, "on_ok", "on_err")\n` + handlers),
    patch: build('patch', `web_request("PATCH", "/echo", "{}", "", 1000, "on_ok", "on_err")\n` + handlers),
    // 400 ms, not 100: on a loaded runner the browser can spend longer than that
    // starting the fetch, and the request then never reaches the server to be counted.
    timeout: build('timeout', `web_request("GET", "/slow", "{}", "", 400, "on_ok", "on_err")\n` + handlers),
    status500: build('status500', `web_request("GET", "/error", "{}", "", 1000, "on_ok", "on_err")\n` + handlers),
    corsPost: build('corsPost', `web_post("http://127.0.0.1:${corsPort}/echo", "cross", "on_ok", "on_err")\n` + handlers),
    proxyPost: build(
      'proxyPost',
      `web_post("http://127.0.0.1:${corsPort}/proxy?url=http%3A%2F%2F127.0.0.1%3A${mainPort}%2Fecho", "proxy", "on_ok", "on_err")\n` +
        handlers,
    ),
  };

  // Pick a free port for the DevTools endpoint.
  const probe = await staticServer({ cors: false });
  const cdpPort = probe.address().port;
  await new Promise((ok) => probe.close(ok));

  const profile = join(root, 'chrome-profile');
  browser = spawn(
    chrome,
    [
      '--headless',
      '--no-sandbox',
      '--disable-gpu',
      '--disable-dev-shm-usage',
      '--disable-extensions',
      `--remote-debugging-port=${cdpPort}`,
      `--user-data-dir=${profile}`,
      'about:blank',
    ],
    { stdio: 'ignore' },
  );
  let ready = false;
  for (let i = 0; i < 120; i++) {
    try {
      await fetch(`http://127.0.0.1:${cdpPort}/json/version`);
      ready = true;
      break;
    } catch {
      await sleep(100);
    }
  }
  if (!ready) throw new Error('Chromium DevTools endpoint did not start');

  const base = `http://127.0.0.1:${mainPort}`;
  const ok = await cdp(cdpPort, base + routes.ok);
  check('top-level fetch reaches success handler', ok.out === '{"msg":"e2e-ok"}', JSON.stringify(ok));

  const rel = await cdp(cdpPort, base + routes.rel);
  check('relative URL resolves next to the page', rel.out === '{"msg":"rel-ok"}', JSON.stringify(rel));

  const click = await cdp(cdpPort, base + routes.click, { click: true });
  check('click handler fetch reaches success handler', click.out === '{"msg":"e2e-ok"}', JSON.stringify(click));

  const missing = await cdp(cdpPort, base + routes.missing);
  check('HTTP 404 reaches the error handler', missing.out.startsWith('error:') && missing.out.includes('404'), JSON.stringify(missing));

  const cors = await cdp(cdpPort, base + routes.cors);
  check('CORS response reaches the success handler', cors.out === '{"msg":"e2e-ok"}', JSON.stringify(cors));

  const blocked = await cdp(cdpPort, base + routes.blocked);
  check('blocked CORS reaches the error handler', blocked.out.startsWith('error:'), JSON.stringify(blocked));

  const storage = await cdp(cdpPort, base + routes.storage);
  check('web_storage still works', storage.out === 'v', JSON.stringify(storage));

  const render = await cdp(cdpPort, base + routes.render);
  check('web_render still works', render.out === 'rendered', JSON.stringify(render));

  const events = await cdp(cdpPort, base + routes.events, { click: true });
  check('DOM events still work', events.out === 'clicked', JSON.stringify(events));

  const bad = await cdp(cdpPort, base + routes.badhandler, { selector: '#error' });
  check(
    'non-string handlers show CTX302',
    bad.out.includes('CTX302') && bad.out.includes('web_fetch expects strings'),
    JSON.stringify(bad),
  );

  const post = await cdp(cdpPort, base + routes.post);
  const postJson = asJson(post.out);
  const postBody = postJson && asJson(postJson.body);
  check(
    'POST reaches success handler with body',
    postBody?.method === 'POST' && postBody?.body === 'hello',
    JSON.stringify(post),
  );

  const put = await cdp(cdpPort, base + routes.put);
  const putJson = asJson(put.out);
  const putBody = putJson && asJson(putJson.body);
  check(
    'PUT sends headers and body',
    putBody?.method === 'PUT' && putBody?.header === 'yes' && putBody?.body === 'payload',
    JSON.stringify(put),
  );

  const del = await cdp(cdpPort, base + routes.del);
  const delJson = asJson(del.out);
  const delBody = delJson && asJson(delJson.body);
  check('DELETE reaches success handler', delBody?.method === 'DELETE', JSON.stringify(del));

  const patch = await cdp(cdpPort, base + routes.patch);
  const patchJson = asJson(patch.out);
  const patchBody = patchJson && asJson(patchJson.body);
  check('PATCH reaches success handler', patchBody?.method === 'PATCH', JSON.stringify(patch));

  const timeout = await cdp(cdpPort, base + routes.timeout);
  check(
    'timeout reaches error handler',
    timeout.out.startsWith('error:') &&
      (timeout.out.includes('aborted') || timeout.out.includes('AbortError')),
    JSON.stringify(timeout),
  );

  const status500 = await cdp(cdpPort, base + routes.status500);
  const statusJson = asJson(status500.out);
  check(
    '500 response exposes status and body',
    statusJson?.status === 500 && statusJson?.body === 'boom',
    JSON.stringify(status500),
  );

  const corsPost = await cdp(cdpPort, base + routes.corsPost);
  const corsPostJson = asJson(corsPost.out);
  const corsPostBody = corsPostJson && asJson(corsPostJson.body);
  check(
    'cross-origin POST reaches success handler',
    corsPostBody?.method === 'POST' && corsPostBody?.body === 'cross',
    JSON.stringify(corsPost),
  );

  const proxyPost = await cdp(cdpPort, base + routes.proxyPost);
  const proxyPostJson = asJson(proxyPost.out);
  const proxyPostBody = proxyPostJson && asJson(proxyPostJson.body);
  check(
    'POST through a proxy reaches success handler',
    proxyPostBody?.method === 'POST' && proxyPostBody?.body === 'proxy',
    JSON.stringify(proxyPost),
  );

  check('server received GET /data.json', requests.includes('GET /data.json'), JSON.stringify(requests));
  check('server received GET /missing.json', requests.includes('GET /missing.json'), JSON.stringify(requests));
  check('server received POST /echo', requests.filter((r) => r === 'POST /echo').length >= 2, JSON.stringify(requests));
  check('server received PUT /echo', requests.includes('PUT /echo'), JSON.stringify(requests));
  check('server received DELETE /echo', requests.includes('DELETE /echo'), JSON.stringify(requests));
  check('server received PATCH /echo', requests.includes('PATCH /echo'), JSON.stringify(requests));
  check('server received GET /slow', requests.includes('GET /slow'), JSON.stringify(requests));
  check('server received GET /error', requests.includes('GET /error'), JSON.stringify(requests));
} catch (error) {
  failures.push(String(error && error.stack ? error.stack : error));
} finally {
  if (browser) {
    browser.kill('SIGKILL');
    await Promise.race([
      new Promise((resolve) => browser.once('exit', resolve)),
      new Promise((resolve) => setTimeout(resolve, 2000)),
    ]);
  }
  for (const server of [mainServer, corsServer, blockedServer]) {
    if (server) await new Promise((ok) => server.close(ok));
  }
  if (!keep) {
    try {
      rmSync(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
    } catch (error) {
      if (!['ENOTEMPTY', 'EBUSY', 'EPERM'].includes(error.code)) throw error;
    }
  }
}

for (const line of results) console.log(line);
if (failures.length) {
  console.error(`\nweb_fetch e2e: ${failures.length} failure(s)`);
  for (const failure of failures) console.error(' - ' + failure);
  process.exit(1);
}
console.log(`\nweb_fetch e2e: ${results.length} checks passed`);
