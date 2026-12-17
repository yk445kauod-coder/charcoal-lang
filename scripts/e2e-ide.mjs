#!/usr/bin/env node
// End-to-end smoke test for the Vite IDE served by cortex-ide.
//
//   node scripts/e2e-ide.mjs [--ide target/debug/cortex-ide]
//                             [--chrome /path/to/chrome]
//                             [--cortex target/debug/cortex] [--keep]
//
// Starts the IDE against a temporary project, opens it in headless Chromium
// over the DevTools protocol, opens main.cortex, clicks Run, and checks that
// the runtime output reaches the output console.

import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import net from 'node:net';

const argv = process.argv.slice(2);
const arg = (name, fallback) => {
  const index = argv.indexOf(name);
  return index >= 0 ? argv[index + 1] : fallback;
};
const ide = resolve(arg('--ide', 'target/debug/cortex-ide'));
const cortex = resolve(
  arg('--cortex', process.env.CORTEX_BIN || join(dirname(ide), 'cortex')),
);
const keep = argv.includes('--keep');
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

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
  console.log('ide e2e: skipped (no Chromium found; pass --chrome PATH)');
  process.exit(0);
}

const failures = [];
const results = [];
function check(name, condition, detail) {
  results.push(`${condition ? 'ok  ' : 'FAIL'} ${name}${condition ? '' : `: ${detail}`}`);
  if (!condition) failures.push(`${name}: ${detail}`);
}

function freePort() {
  return new Promise((ok, fail) => {
    const server = net.createServer();
    server.on('error', fail);
    server.listen(0, '127.0.0.1', () => {
      const port = server.address().port;
      server.close(() => ok(port));
    });
  });
}

async function waitForHttp(url, timeout = 30000) {
  const deadline = Date.now() + timeout;
  let last = '';
  while (Date.now() < deadline) {
    try {
      const response = await fetch(url, { cache: 'no-store' });
      if (response.ok) return response;
      last = `HTTP ${response.status}`;
    } catch (error) {
      last = String(error);
    }
    await sleep(150);
  }
  throw new Error(`timed out waiting for ${url}: ${last}`);
}

async function connectCdp(port) {
  const deadline = Date.now() + 30000;
  let target;
  while (Date.now() < deadline) {
    try {
      const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      target = targets.find((item) => item.type === 'page');
      if (target) break;
    } catch {}
    await sleep(150);
  }
  if (!target) throw new Error('Chromium DevTools endpoint did not expose a page');
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  let nextId = 0;
  const pending = new Map();
  const logs = [];
  const send = (method, params = {}) =>
    new Promise((ok, fail) => {
      const id = ++nextId;
      pending.set(id, { ok, fail });
      socket.send(JSON.stringify({ id, method, params }));
    });
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    if (message.id && pending.has(message.id)) {
      const item = pending.get(message.id);
      pending.delete(message.id);
      message.error ? item.fail(message.error) : item.ok(message.result);
    }
    if (message.method === 'Runtime.exceptionThrown') {
      logs.push(
        `exception: ${message.params.exceptionDetails.exception?.description || message.params.exceptionDetails.text}`,
      );
    }
    if (message.method === 'Runtime.consoleAPICalled' && message.params.type === 'error') {
      logs.push(
        `console.error: ${message.params.args
          .map((arg) => arg.value ?? arg.description ?? '')
          .join(' ')}`,
      );
    }
  });
  await new Promise((ok, fail) => {
    socket.addEventListener('open', ok, { once: true });
    socket.addEventListener('error', fail, { once: true });
  });
  await send('Runtime.enable');
  await send('Page.enable');

  const evaluate = async (expression) => {
    const result = await send('Runtime.evaluate', {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    if (result.exceptionDetails) {
      throw new Error(result.exceptionDetails.exception?.description || result.exceptionDetails.text);
    }
    return result.result.value;
  };
  const waitFor = async (expression, timeout = 30000) => {
    const deadline = Date.now() + timeout;
    while (Date.now() < deadline) {
      try {
        const value = await evaluate(expression);
        if (value) return value;
      } catch {}
      await sleep(150);
    }
    throw new Error(`timed out waiting for: ${expression}`);
  };
  return {
    evaluate,
    waitFor,
    navigate: (url) => send('Page.navigate', { url }),
    logs,
    close: () => socket.close(),
  };
}

let server;
let browser;
let page;
let serverLog = '';
const root = mkdtempSync(join(tmpdir(), 'cortex-ide-e2e-'));
try {
  const port = await freePort();
  const cdpPort = await freePort();
  const profile = join(root, 'chrome-profile');
  server = spawn(ide, [], {
    env: {
      ...process.env,
      CORTEX_BIN: cortex,
      CORTEX_IDE_PROJECT: join(root, 'project'),
      CORTEX_IDE_HOST: '127.0.0.1',
      CORTEX_IDE_PORT: String(port),
    },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  server.stdout.on('data', (chunk) => {
    serverLog += chunk;
  });
  server.stderr.on('data', (chunk) => {
    serverLog += chunk;
  });
  const base = `http://127.0.0.1:${port}`;
  try {
    await waitForHttp(`${base}/api/health`);
  } catch (error) {
    throw new Error(`${error}\nserver log:\n${serverLog}`);
  }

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

  page = await connectCdp(cdpPort);
  await page.navigate(`${base}/`);
  const brand = await page.waitFor(`document.querySelector('.titlebar .brand strong')?.textContent || ''`);
  check('title bar brand', brand === 'Cortex', brand);
  const banner = await page.evaluate(
    `document.querySelector('.connection-banner')?.textContent || ''`,
  );
  check('API connection banner absent', banner === '', banner);
  const hasMainFile = await page.evaluate(`document.body.innerText.includes('main.cortex')`);
  check('main.cortex in file tree', hasMainFile === true, String(hasMainFile));
  const hasEditor = await page.evaluate(`!!document.querySelector('.monaco-editor')`);
  if (!hasEditor) {
    await page.evaluate(
      `[...document.querySelectorAll('button')].find((button) => button.textContent.includes('افتح main.cortex'))?.click()`,
    );
  }
  await page.waitFor(`document.querySelector('.monaco-editor') ? true : false`);
  await sleep(500);
  const hasRunButton = await page.evaluate(
    `!!document.querySelector('.btn-run') && !document.querySelector('.btn-run').disabled`,
  );
  check('run button enabled', hasRunButton === true, String(hasRunButton));
  await page.evaluate(`document.querySelector('.btn-run')?.click()`);
  const output = await page.waitFor(
    `(document.querySelector('.output-console')?.textContent || '').includes('Hello from Cortex!') ? document.querySelector('.output-console').textContent : ''`,
  );
  check('runtime output', output.includes('Hello from Cortex!'), output);
  check('demo greeting output', output.includes('Welcome, Youssef'), output);
  check('browser exceptions', page.logs.length === 0, page.logs.join(' | '));
  page.close();
} catch (error) {
  failures.push(String(error));
  results.push(`FAIL ${String(error)}`);
  if (page) {
    try {
      const state = await page.evaluate(
        `JSON.stringify({ url: location.href, title: document.title, body: document.body?.innerText?.slice(0, 1500) || '', html: document.documentElement?.outerHTML?.slice(0, 800) || '' })`,
      );
      results.push(`page state: ${state}`);
      results.push(`browser logs: ${page.logs.join(' | ') || '(none)'}`);
    } catch (inspectError) {
      results.push(`page state unavailable: ${String(inspectError)}`);
    }
  }
  if (serverLog) results.push(`server log: ${serverLog.slice(-1500)}`);
} finally {
  if (browser) browser.kill('SIGKILL');
  if (server) server.kill('SIGKILL');
  if (keep) {
    console.log(`ide e2e artifacts: ${root}`);
  } else {
    rmSync(root, { recursive: true, force: true });
  }
}

for (const line of results) console.log(line);
if (failures.length > 0) {
  console.error(`ide e2e: ${failures.length} failure(s)`);
  process.exit(1);
}
console.log('ide e2e: all checks passed');
