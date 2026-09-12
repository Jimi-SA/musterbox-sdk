// browser-integration.mjs — comprehensive browser integration test suite.
//
// Drives the certified WASM runtime through every public interface against a
// mock MusterBox auth backend, across all installed Playwright browsers
// (chromium, firefox, webkit). Covers success and failure paths:
//
//   lifecycle      init, config (valid + invalid), start, submit, tick, poll,
//                  diagnostics, shutdown, singleton release
//   auth-success   authenticate() against the mock backend
//   auth-failure   wrong password -> typed MusterBoxError, page stays sane
//   refresh        token rotation via /auth/validate
//   logout         server revocation + local credential clear
//   persist        localStorage credential store (session persistence)
//   persist-restored  fresh page reload -> session restored without re-auth
//   offline        backend down -> clean typed failure
//   recover        backend back up -> operations succeed again
//
// Usage: node scripts/browser-integration.mjs [--browser chromium] [--browser firefox] [--browser webkit]
//        (defaults to all installed browsers)

import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, normalize, resolve } from 'node:path';
import { chromium, firefox, webkit } from 'playwright';

const REPO = resolve(import.meta.dirname, '..');

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.wasm': 'application/wasm',
  '.map': 'application/json',
  '.ts': 'text/plain',
};

function serveStatic() {
  const server = createServer(async (req, res) => {
    try {
      let pathname = decodeURIComponent(new URL(req.url, 'http://x').pathname);
      if (pathname === '/') pathname = '/examples/browser-integration/index.html';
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
  return new Promise((resolvePort) => server.listen(0, '127.0.0.1', () => resolvePort(server)));
}

// Minimal, in-memory MusterBox auth backend implementing the wire contract in
// crates/musterbox-session/src/contract.rs:
//   POST /user/login        credentials -> {accessToken, refreshToken, expiresIn, user, requiresOTP}
//   POST /auth/validate     x-refresh-token rotation
//   POST /user/s/logout     server-side revocation
function createMockBackend() {
  const users = new Map([['player', 'hunter2']]);
  const validRefresh = new Map(); // refreshToken -> identifier
  let offline = false;

  const b64 = (s) => Buffer.from(s).toString('base64url');
  const issue = (identifier) => {
    const now = Math.floor(Date.now() / 1000);
    const accessToken = `at.${b64(JSON.stringify({ sub: identifier, exp: now + 3600 }))}`;
    const refreshToken = `rt.${b64(JSON.stringify({ sub: identifier, exp: now + 7 * 86400 }))}`;
    validRefresh.set(refreshToken, identifier);
    return {
      accessToken,
      refreshToken,
      expiresIn: 3600,
      user: { id: identifier, name: 'Player', gameId: 'it-game' },
      requiresOTP: false,
    };
  };

  const cors = {
    'Access-Control-Allow-Origin': '*',
    'Access-Control-Allow-Methods': 'POST, OPTIONS',
    'Access-Control-Allow-Headers': 'content-type, authorization, x-refresh-token, x-device-id, user-agent',
    'Access-Control-Max-Age': '600',
  };

  const server = createServer(async (req, res) => {
    if (req.method === 'OPTIONS') {
      res.writeHead(204, cors).end();
      return;
    }
    if (offline) {
      res.writeHead(503, { ...cors, 'Content-Type': 'application/json' }).end(JSON.stringify({ message: 'offline' }));
      return;
    }
    let body = '';
    for await (const chunk of req) body += chunk;
    const url = new URL(req.url, 'http://x');
    const json = (code, obj) => {
      res.writeHead(code, { ...cors, 'Content-Type': 'application/json' }).end(JSON.stringify(obj));
    };
    try {
      if (req.method === 'POST' && url.pathname === '/api/v1/user/login') {
        const b = JSON.parse(body || '{}');
        if (users.get(b.identifier) !== b.password) {
          json(401, { message: 'invalid credentials' });
          return;
        }
        json(200, issue(b.identifier));
        return;
      }
      if (req.method === 'POST' && url.pathname === '/api/v1/auth/validate') {
        const rt = req.headers['x-refresh-token'];
        if (rt && validRefresh.has(rt)) {
          json(200, issue(validRefresh.get(rt)));
          return;
        }
        json(401, { message: 'invalid refresh token' });
        return;
      }
      if (req.method === 'POST' && url.pathname === '/api/v1/user/s/logout') {
        res.writeHead(204, cors).end();
        return;
      }
      json(404, { message: 'not found' });
    } catch {
      json(500, { message: 'mock error' });
    }
  });

  return {
    server,
    start: () => new Promise((r) => server.listen(0, '127.0.0.1', r)),
    port: () => server.address().port,
    setOffline(v) {
      offline = v;
    },
    close: () => new Promise((r) => server.close(r)),
  };
}

// Ordered integration scenarios. Each entry: { name, backend: bool,
//   offlineBefore: bool, offlineAfter: bool, reload: bool }
const SCENARIOS = [
  { name: 'lifecycle', backend: false },
  { name: 'auth-success', backend: true },
  { name: 'auth-failure', backend: true },
  { name: 'refresh', backend: true },
  { name: 'logout', backend: true },
  { name: 'persist', backend: true, reload: 'persist-restored' },
  { name: 'offline', backend: true, offlineBefore: true, reload: 'recover' },
];

const BROWSERS = { chromium, firefox, webkit };

async function runScenario(context, port, backendPort, scenario, offline) {
  const url =
    `http://127.0.0.1:${port}/examples/browser-integration/index.html` +
    `?scenario=${scenario}${backendPort ? `&backend=${encodeURIComponent(`http://127.0.0.1:${backendPort}/api/v1`)}` : ''}`;
  const page = await context.newPage();
  const errors = [];
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  page.on('pageerror', (e) => errors.push(String(e)));

  await page.goto(url, { waitUntil: 'load', timeout: 60_000 });
  let title;
  try {
    await page.waitForFunction(() => /^(PASS|FAIL)$/.test(document.title), { timeout: 60_000 });
    title = await page.title();
  } catch {
    title = await page.title().catch(() => '(no title)');
  }
  let result = '';
  try {
    result = await page.evaluate(() => document.getElementById('result')?.textContent ?? '');
  } catch {}
  await page.close();
  return { title, result, errors };
}

async function main() {
  const requested = process.argv
    .map((a, i) => (a === '--browser' ? process.argv[i + 1] : null))
    .filter(Boolean);
  const browserNames = requested.length > 0 ? requested : Object.keys(BROWSERS);

  const staticServer = await serveStatic();
  const staticPort = staticServer.address().port;
  const backend = createMockBackend();
  await backend.start();
  const backendPort = backend.port();

  let failures = 0;
  const summary = [];

  for (const name of browserNames) {
    const launch = BROWSERS[name];
    if (!launch) {
      console.error(`unknown browser: ${name} (have ${Object.keys(BROWSERS).join(', ')})`);
      failures += 1;
      continue;
    }
    let browser;
    let context;
    try {
      browser = await launch.launch();
      context = await browser.newContext();
    } catch (error) {
      console.error(`browser-integration: ${name} launch FAILED (not installed?): ${error.message.split('\n')[0]}`);
      failures += 1;
      continue;
    }
    let sawFailure = false;
    for (const scenario of SCENARIOS) {
      const run = async (scName, offline) => {
        const { title, result, errors } = await runScenario(
          context,
          staticPort,
          scenario.backend ? backendPort : null,
          scName,
          offline,
        );
        const pass = title === 'PASS';
        if (!pass) sawFailure = true;
        const detail = result.replaceAll('\n', ' | ').slice(0, 300);
        const extra = pass ? '' : `  ${detail}${errors.length ? `  console: ${errors.slice(0, 2).join(' | ')}` : ''}`;
        process.stdout.write(`browser-integration: ${name} ${scName} ... ${pass ? 'PASS' : 'FAIL'}${extra}\n`);
        summary.push(`${name}:${scName}=${pass ? 'PASS' : 'FAIL'}`);
      };

      backend.setOffline(Boolean(scenario.offlineBefore));
      await run(scenario.name, Boolean(scenario.offlineBefore));
      if (scenario.offlineAfter === false || scenario.offlineAfter === true) {
        backend.setOffline(scenario.offlineAfter);
      }
      if (scenario.reload) {
        backend.setOffline(false);
        await run(scenario.reload, false);
      }
    }
    await context.close();
    await browser.close();
    if (sawFailure) failures += 1;
  }

  await backend.close();
  staticServer.close();

  const total = summary.length;
  const passed = summary.filter((s) => s.endsWith('PASS')).length;
  console.log(`\nbrowser-integration: ${passed}/${total} scenario-runs passed (${browserNames.join(', ')})`);
  process.exit(failures === 0 && passed === total ? 0 : 1);
}

main();
