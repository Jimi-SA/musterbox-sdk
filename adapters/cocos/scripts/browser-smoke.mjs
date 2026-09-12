#!/usr/bin/env node
// browser-smoke.mjs — real-browser integration test for @musterbox/cocos.
//
// Runs the adapter's engine-agnostic core (LifecycleManager + EventDispatcher)
// against the *certified* @musterbox/sdk-js + @musterbox/sdk-wasm in headless
// Chromium, served exactly the way the MusterBox build template serves them
// (import map + window.MusterBoxWeb facade). This is the executable browser
// gate that does not require a Cocos Creator install (the Cocos-editor build
// stays a separate, documented gate).
//
//   node adapters/cocos/scripts/browser-smoke.mjs
//
// Exit code 0 = PASS, 1 = FAIL (prints the page log).

import { chromium } from 'playwright';
import http from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

// Script lives at adapters/cocos/scripts/ — repo root is three levels up.
const REPO = resolve(fileURLToPath(new URL('../../../', import.meta.url)));
const DIST = resolve(join(REPO, 'adapters/cocos/dist'));
const PAGE = resolve(join(REPO, 'adapters/cocos/tests/browser/smoke.html'));

const TYPES = new Map([
  ['.html', 'text/html'],
  ['.js', 'text/javascript'],
  ['.wasm', 'application/wasm'],
  ['.d.ts', 'text/plain'],
  ['.json', 'application/json'],
]);

function route(url) {
  const pathname = decodeURIComponent(new URL(url, 'http://x').pathname);
  if (pathname === '/' || pathname === '/smoke.html') return PAGE;
  if (pathname.startsWith('/packages/')) {
    return resolve(REPO, pathname.replace(/^\/packages\//, 'packages/'));
  }
  if (pathname.startsWith('/adapter/')) {
    return resolve(DIST, pathname.replace(/^\/adapter\//, ''));
  }
  return null;
}

const server = http.createServer(async (req, res) => {
  try {
    const file = route(req.url ?? '/');
    if (!file || !file.startsWith(REPO)) {
      res.writeHead(404).end('not found');
      return;
    }
    const body = await readFile(file);
    res.writeHead(200, {
      'Content-Type': TYPES.get(extname(file)) ?? 'application/octet-stream',
      'Cache-Control': 'no-store',
    });
    res.end(body);
  } catch {
    res.writeHead(404).end('not found');
  }
});

function waitForServer(port) {
  return new Promise((resolveReady) => {
    const start = Date.now();
    const probe = () => {
      http.get({ port, hostname: '127.0.0.1', path: '/' }, () => resolveReady()).on('error', () => {
        if (Date.now() - start > 10000) throw new Error('server did not start');
        setTimeout(probe, 50);
      });
    };
    probe();
  });
}

const port = 0; // ephemeral
await new Promise((resolveReady) => server.listen(port, '127.0.0.1', resolveReady));
const address = server.address();
const baseUrl = `http://127.0.0.1:${address.port}`;
await waitForServer(address.port);

const browser = await chromium.launch();
const page = await browser.newPage();
page.on('console', (msg) => console.log(`  [browser] ${msg.text()}`));
page.on('pageerror', (error) => console.log(`  [browser] pageerror: ${error.message}`));

await page.goto(`${baseUrl}/smoke.html`);
await page.waitForFunction('window.__RESULT !== undefined', null, { timeout: 30000 });
const result = await page.evaluate('window.__RESULT');
const logText = await page.textContent('#log');
console.log(logText);

await browser.close();
server.close();

if (result !== 'PASS') {
  console.error(`browser-smoke: FAILED (window.__RESULT=${result})`);
  process.exit(1);
}
console.log('browser-smoke: PASSED (real wasm + adapter in headless Chromium)');
