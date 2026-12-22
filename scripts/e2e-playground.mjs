#!/usr/bin/env node
// Boots docs/playground in headless Chromium and asserts that every shipped
// example compiles and runs. Guards against the wasm runtime and app.js
// drifting apart (a missing host import used to break the whole page).
//
//   node scripts/e2e-playground.mjs [--chrome PATH]

import { spawn } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, resolve } from 'node:path';

const argv = process.argv.slice(2);
const arg = (name, fallback) => {
  const i = argv.indexOf(name);
  return i >= 0 ? argv[i + 1] : fallback;
};

const root = resolve('docs');
const chrome = arg('--chrome', process.env.CHROME || 'chromium');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const types = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.wasm': 'application/wasm',
  '.svg': 'image/svg+xml',
  '.cortex': 'text/plain; charset=utf-8',
  '.png': 'image/png',
  '.json': 'application/json',
};

const server = createServer((req, res) => {
  const path = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  const file = join(root, path.endsWith('/') ? `${path}index.html` : path);
  try {
    const body = readFileSync(file);
    res.writeHead(200, { 'content-type': types[extname(file)] || 'application/octet-stream' });
    res.end(body);
  } catch {
    res.writeHead(404).end('not found');
  }
});
await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
const port = server.address().port;

const devtools = 9334;
const browser = spawn(
  chrome,
  [
    '--headless=new',
    `--remote-debugging-port=${devtools}`,
    '--no-sandbox',
    '--disable-gpu',
    '--no-first-run',
    'about:blank',
  ],
  { stdio: 'ignore' },
);

async function session(wsUrl) {
  const ws = new WebSocket(wsUrl);
  const pending = new Map();
  let id = 0;
  await new Promise((ok, err) => {
    ws.addEventListener('open', ok);
    ws.addEventListener('error', err);
  });
  ws.addEventListener('message', (ev) => {
    const msg = JSON.parse(ev.data);
    const p = pending.get(msg.id);
    if (!p) return;
    pending.delete(msg.id);
    msg.error ? p.err(new Error(JSON.stringify(msg.error))) : p.ok(msg.result);
  });
  return {
    send: (method, params = {}) =>
      new Promise((ok, err) => {
        const n = ++id;
        pending.set(n, { ok, err });
        ws.send(JSON.stringify({ id: n, method, params }));
      }),
    close: () => ws.close(),
  };
}

async function runExample(name) {
  const url = `http://127.0.0.1:${port}/playground/?example=${name}`;
  const target = await (
    await fetch(`http://127.0.0.1:${devtools}/json/new?${encodeURIComponent(url)}`, { method: 'PUT' })
  ).json();
  const { send, close } = await session(target.webSocketDebuggerUrl);
  await send('Runtime.enable');
  const evaluate = async (expression) =>
    (await send('Runtime.evaluate', { expression, returnByValue: true })).result.value;

  let status = '';
  const deadline = Date.now() + 30000;
  while (Date.now() < deadline) {
    status = (await evaluate(`document.getElementById('status')?.textContent || ''`)) || '';
    if (status === 'Done' || status === 'Error' || status === 'Handler error') break;
    await sleep(200);
  }
  let output = '';
  const outputDeadline = Date.now() + 10000;
  while (Date.now() < outputDeadline) {
    output = (await evaluate(`document.getElementById('output')?.textContent || ''`)) || '';
    if (output.trim()) break;
    await sleep(250);
  }
  const canvas = await evaluate(`Boolean(document.querySelector('#output canvas, #app canvas'))`);
  await fetch(`http://127.0.0.1:${devtools}/json/close/${target.id}`);
  close();
  return { status, output, canvas };
}

async function runSharedLinkAttack() {
  const payload = Buffer.from(
    'web_render("<img src=x onerror=window.__xss=1>")',
    'utf8',
  ).toString('base64url');
  const url = `http://127.0.0.1:${port}/playground/#s=${payload}`;
  const target = await (
    await fetch(`http://127.0.0.1:${devtools}/json/new?${encodeURIComponent(url)}`, { method: 'PUT' })
  ).json();
  const { send, close } = await session(target.webSocketDebuggerUrl);
  await send('Runtime.enable');
  const evaluate = async (expression) =>
    (await send('Runtime.evaluate', { expression, returnByValue: true })).result.value;

  let source = '';
  const deadline = Date.now() + 30000;
  while (Date.now() < deadline) {
    source = (await evaluate(`document.getElementById('source')?.value || ''`)) || '';
    if (source.includes('web_render')) break;
    await sleep(200);
  }
  const result = await evaluate(`({
    xss: window.__xss === 1,
    sanitized: sanitizeHtml('<img src=x onerror=window.__xss=2><a href="javascript:alert(1)">x</a>')
  })`);
  await fetch(`http://127.0.0.1:${devtools}/json/close/${target.id}`);
  close();
  const loaded = source.includes('web_render');
  const sanitized = !/onerror|javascript:/i.test(result.sanitized || '');
  return { loaded, xss: Boolean(result.xss), sanitized };
}

// The gallery lives in app.js; read it so the test cannot drift from the page.
const appSource = readFileSync(resolve('docs/playground/app.js'), 'utf8');
const examples = [...appSource.matchAll(/\{ id: '([a-z]+)', title: '[^']+', file: '/g)].map(([, id]) => ({
  name: id,
  network: id === 'fetch',
}));
if (!examples.length) throw new Error('no examples found in docs/playground/app.js');
let failures = 0;
try {
  for (let i = 0; i < 100; i += 1) {
    try {
      await fetch(`http://127.0.0.1:${devtools}/json/version`);
      break;
    } catch {
      await sleep(200);
    }
  }
  const attack = await runSharedLinkAttack();
  const attackOk = attack.loaded && !attack.xss && attack.sanitized;
  if (!attackOk) failures += 1;
  console.log(
    `${attackOk ? 'ok  ' : 'FAIL'} share-link   loaded=${attack.loaded} xss=${attack.xss} ` +
      `sanitized=${attack.sanitized}`,
  );
  for (const { name, network } of examples) {
    const { status, output, canvas } = await runExample(name);
    const ok = status === 'Done' && output.trim().length > 0 && !/Could not start/.test(output);
    const fatal = !ok && !network;
    if (fatal) failures += 1;
    console.log(
      `${ok ? 'ok  ' : fatal ? 'FAIL' : 'warn'} ${name.padEnd(12)} status=${JSON.stringify(status)} ` +
        `output=${JSON.stringify(output.slice(0, 60))}${canvas ? ' canvas=yes' : ''}`,
    );
  }
} finally {
  browser.kill();
  server.close();
}

if (failures) {
  console.error(`${failures} playground example(s) failed`);
  process.exit(1);
}
console.log(`all ${examples.length} playground examples ran`);
