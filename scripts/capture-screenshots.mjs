#!/usr/bin/env node
// Regenerates the images in docs/assets from the real playground.
//
//   node scripts/capture-screenshots.mjs [--chrome PATH] [--out DIR]
//
// Serves docs/ locally, drives headless Chromium over the DevTools protocol and
// writes the screenshots plus the tour GIF. Nothing here is mocked: every frame
// is the shipped page running the shipped cortex.wasm.

import { spawn, execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, resolve } from 'node:path';

const argv = process.argv.slice(2);
const arg = (name, fallback) => {
  const i = argv.indexOf(name);
  return i >= 0 ? argv[i + 1] : fallback;
};

const root = resolve(arg('--root', 'docs'));
const out = resolve(arg('--out', join(root, 'assets')));
const chrome = arg('--chrome', process.env.CHROME || 'chromium');
const remoteBase = arg('--base', '');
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

function serve(dir) {
  const server = createServer((req, res) => {
    const path = decodeURIComponent(new URL(req.url, 'http://x').pathname);
    const file = join(dir, path.endsWith('/') ? `${path}index.html` : path);
    try {
      const body = readFileSync(file);
      res.writeHead(200, { 'content-type': types[extname(file)] || 'application/octet-stream' });
      res.end(body);
    } catch {
      res.writeHead(404).end('not found');
    }
  });
  return new Promise((ok) => server.listen(0, '127.0.0.1', () => ok(server)));
}

async function connect(port) {
  const deadline = Date.now() + 20000;
  while (Date.now() < deadline) {
    try {
      const version = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json();
      return version.webSocketDebuggerUrl;
    } catch {
      await sleep(200);
    }
  }
  throw new Error('chromium did not open a DevTools port');
}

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
  const send = (method, params = {}) =>
    new Promise((ok, err) => {
      const n = ++id;
      pending.set(n, { ok, err });
      ws.send(JSON.stringify({ id: n, method, params }));
    });
  return { send, close: () => ws.close() };
}

async function shoot(port, url, file, { width = 1280, height = 900, wait = 1200, full = true, crop = '' } = {}) {
  const target = await (
    await fetch(`http://127.0.0.1:${port}/json/new?${encodeURIComponent(url)}`, { method: 'PUT' })
  ).json();
  const { send, close } = await session(target.webSocketDebuggerUrl);
  await send('Page.enable');
  await send('Runtime.enable');
  await send('Emulation.setDeviceMetricsOverride', {
    width,
    height,
    deviceScaleFactor: 2,
    mobile: false,
  });
  const deadline = Date.now() + 40000;
  while (Date.now() < deadline) {
    const r = await send('Runtime.evaluate', {
      expression: `document.getElementById('status')?.textContent || ''`,
      returnByValue: true,
    });
    if ((r.result.value || '').startsWith('Ran')) break;
    await sleep(250);
  }
  await sleep(wait);
  let clip;
  if (crop) {
    const r = await send('Runtime.evaluate', {
      expression: `(() => { const els = [...document.querySelectorAll(${JSON.stringify(crop)})]; if (!els.length) return null; const boxes = els.map((el) => el.getBoundingClientRect()); const x = Math.min(...boxes.map((b) => b.x)); const y = Math.min(...boxes.map((b) => b.y)); const r = Math.max(...boxes.map((b) => b.right)); const btm = Math.max(...boxes.map((b) => b.bottom)); return { x: x + scrollX - 8, y: y + scrollY - 8, width: r - x + 16, height: btm - y + 16 }; })()`,
      returnByValue: true,
    });
    if (!r.result.value) throw new Error(`no element matches ${crop}`);
    clip = { ...r.result.value, scale: 1 };
  } else if (full) {
    const metrics = await send('Page.getLayoutMetrics');
    const size = metrics.cssContentSize;
    clip = { x: 0, y: 0, width: size.width, height: size.height, scale: 1 };
  } else {
    clip = { x: 0, y: 0, width, height, scale: 1 };
  }
  const shot = await send('Page.captureScreenshot', {
    format: 'png',
    captureBeyondViewport: full || Boolean(crop),
    clip,
  });
  writeFileSync(file, Buffer.from(shot.data, 'base64'));
  await fetch(`http://127.0.0.1:${port}/json/close/${target.id}`);
  close();
  console.log('wrote', file);
}

const server = remoteBase ? null : await serve(root);
const port = server ? server.address().port : 0;
const devtools = 9333;
const browser = spawn(chrome, [
  '--headless=new',
  `--remote-debugging-port=${devtools}`,
  '--no-sandbox',
  '--disable-gpu',
  '--hide-scrollbars',
  '--no-first-run',
  '--window-size=1440,900',
  'about:blank',
], { stdio: 'ignore' });

try {
  await connect(devtools);
  mkdirSync(out, { recursive: true });
  const base = remoteBase || `http://127.0.0.1:${port}/playground/`;
  if (!base.endsWith('/')) base += '/';
  const shots = [
    ['playground-hero.png', `${base}?example=hello`, { full: false, height: 1000 }],
    ['playground-hello.png', `${base}?example=hello`, { crop: '.workspace > *' }],
    ['playground-chart.png', `${base}?example=chart`, { crop: '.workspace > *', wait: 2000 }],
    ['playground-fetch.png', `${base}?example=fetch`, { crop: '.workspace > *', wait: 2500 }],
    ['playground-classes.png', `${base}?example=classes`, { crop: '.workspace > *' }],
    ['playground-arabic.png', `${base}?example=arabic`, { crop: '.workspace > *' }],
  ];
  for (const [name, url, opts] of shots) await shoot(devtools, url, join(out, name), opts);
} finally {
  browser.kill();
  server?.close();
}
