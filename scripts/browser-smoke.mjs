// browser-smoke.mjs — real-execution smoke tests for the WASM runtime.
//
// Serves examples/ + packages/ over a local HTTP server and drives a bundled
// headless Chromium against each example page, asserting the page rendered the
// SDK lifecycle marker (document.title === "PASS").
//
// Usage:
//   node scripts/browser-smoke.mjs [URL_OR_PAGE ...]
//   node scripts/browser-smoke.mjs --all
//
// Pages that need a compile/bundle step are rebuilt first (see PREBUILD).

import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, normalize, resolve } from 'node:path';
import { spawn } from 'node:child_process';
import { chromium } from 'playwright';

const REPO = resolve(import.meta.dirname, '..');

// Targets that need a build step before they can be served (compiled/bundled
// example sources). Keyed by the target URL prefix; values are npm scripts.
const PREBUILD = new Map([
  ['/examples/browser-ts/', 'build:ts-example'],
  ['/examples/browser-react/', 'build:react-example'],
  ['/examples/browser-vue/', 'build:vue-example'],
]);

function prebuild(target) {
  for (const [prefix, script] of PREBUILD) {
    if (target.startsWith(prefix)) {
      return new Promise((resolveRun) => {
        const child = spawn('npm', ['run', script], {
          cwd: REPO,
          stdio: ['ignore', 'pipe', 'pipe'],
        });
        let err = '';
        child.stderr.on('data', (d) => { err += d; });
        child.on('close', (code) => {
          if (code !== 0) {
            throw new Error(`prebuild ${script} failed:\n${err.slice(0, 800)}`);
          }
          resolveRun();
        });
      });
    }
  }
}

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.ts': 'text/plain',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.wasm': 'application/wasm',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
  '.map': 'application/json',
};

function serve() {
  const server = createServer(async (req, res) => {
    try {
      let pathname = decodeURIComponent(new URL(req.url, 'http://x').pathname);
      if (pathname === '/') pathname = '/examples/browser/index.html';
      const file = normalize(join(REPO, pathname));
      if (!file.startsWith(REPO)) {
        res.writeHead(403).end('forbidden');
        return;
      }
      const body = await readFile(file);
      res.writeHead(200, {
        'Content-Type': MIME[extname(file)] ?? 'application/octet-stream',
        'Cross-Origin-Opener-Policy': 'same-origin',
      });
      res.end(body);
    } catch {
      res.writeHead(404).end('not found');
    }
  });
  return new Promise((resolvePort) => {
    server.listen(0, '127.0.0.1', () => resolvePort(server));
  });
}

// Godot's engine wasm is ~40MB and Cocos boots a full engine + wasm SDK;
// give the heavyweight pages more time.
const TIMEOUTS = {
  '/examples/godot-html5/index.html': 120_000,
  '/adapters/cocos/demo/build/web-desktop/index.html': 120_000,
};

async function drivePage(browser, url) {
  const page = await browser.newPage();
  const consoleErrors = [];
  page.on('console', (msg) => {
    if (msg.type() === 'error') consoleErrors.push(msg.text());
  });
  page.on('pageerror', (err) => consoleErrors.push(String(err)));

  await page.goto(url, { waitUntil: 'load', timeout: 120_000 });

  const timeout = TIMEOUTS[new URL(url).pathname] ?? 60_000;
  let title;
  try {
    await page.waitForFunction(
      () => /^(PASS|FAIL)$/.test(document.title),
      { timeout },
    );
    title = await page.title();
  } catch {
    title = await page.title().catch(() => '(no title)');
  }

  let result = '(no result element)';
  try {
    result = await page.evaluate(() =>
      (document.getElementById('result')?.textContent ?? '').trim());
  } catch { /* page may have unloaded */ }

  await page.close();
  return { title, result, consoleErrors };
}

const targets = process.argv.includes('--all')
  ? [
      '/examples/browser/index.html',
      '/examples/browser-ts/index.html',
      '/examples/browser-react/index.html',
      '/examples/browser-vue/index.html',
      '/examples/godot-html5/index.html',
      '/adapters/cocos/demo/build/web-desktop/index.html',
    ]
  : process.argv.slice(2).map((a) => (a.startsWith('/') ? a : `/${a}`));

const server = await serve();
const port = server.address().port;
const browser = await chromium.launch();

let failures = 0;
for (const target of targets) {
  const url = `http://127.0.0.1:${port}${target}`;
  process.stdout.write(`browser-smoke: ${target} ... `);
  try {
    await prebuild(target);
  } catch (error) {
    failures += 1;
    console.log(`FAIL (prebuild: ${error.message})`);
    continue;
  }
  const { title, result, consoleErrors } = await drivePage(browser, url);
  const godot = target === '/examples/godot-html5/index.html';
  const pass = title === 'PASS' && (!godot || result.trim().length > 0);
  if (pass) {
    console.log('PASS');
  } else {
    failures += 1;
    const details = consoleErrors.slice(0, 3).join(' | ');
    console.log(`FAIL  title=${title}  results: ${result.replaceAll('\n', ' | ')}${details ? `  console: ${details}` : ''}`);
  }
}

await browser.close();
server.close();
process.exit(failures === 0 ? 0 : 1);
