// verify-node-tarball.mjs — Install the dist/javascript tarballs in a clean
// Node >= 20 project and run a full lifecycle smoke (ADR-086 gate 5).
//
//   create -> start -> submitEvent -> tick -> pollEvents -> shutdown
//
// Usage: node scripts/verify-node-tarball.mjs
// Exit code 0 on success, 1 on any failure.

import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const ROOT = process.cwd();
const DIST = join(ROOT, 'dist', 'javascript');
const VERSION = '1.0.0';

const tarballs = [
  join(DIST, `musterbox-sdk-wasm-${VERSION}.tgz`),
  join(DIST, `musterbox-sdk-js-${VERSION}.tgz`),
  join(DIST, `musterbox-sdk-ts-${VERSION}.tgz`),
];

for (const t of tarballs) {
  if (!/\.tgz$/.test(t)) throw new Error(`not a tarball: ${t}`);
}

const smoke = `
import { createMusterBox, MusterBox, MusterBoxError } from '@musterbox/sdk-js';

const box = await createMusterBox({ gameId: 'node-gate', environment: 'sandbox' });

// A second runtime while one is live must be rejected (page-level singleton).
let guardFired = false;
try {
  const dup = new MusterBox({ gameId: 'x', environment: 'sandbox' });
  await dup.init();
} catch (e) {
  guardFired = e instanceof MusterBoxError && e.code === 'ALREADY_INITIALIZED';
}
if (!guardFired) throw new Error('singleton guard did not fire while a runtime was live');

const startStatus = await box.start();
if (!startStatus || typeof startStatus !== 'object') throw new Error('start() returned no status');

box.submitEvent('gate.ready', { via: 'npm-tarball' });
await box.tick();
const events = box.pollEvents();
if (!Array.isArray(events) || events.length < 1) throw new Error('no events drained');

const status = box.getStatus();
if (!status || typeof status !== 'object') throw new Error('getStatus() returned no status');

await box.shutdown();

// shutdown() releases the singleton: a fresh runtime may now be created.
const again = await createMusterBox({ gameId: 'node-gate-2', environment: 'sandbox' });
await again.shutdown();

console.log('verify-node-tarball: NODE LIFECYCLE SMOKE PASS');
`;

let dir;
try {
  dir = mkdtempSync(join(tmpdir(), 'musterbox-node-gate-'));
  const pkg = join(dir, 'package.json');
  writeFileSync(pkg, JSON.stringify({ name: 'musterbox-node-gate', private: true, type: 'module' }));
  execFileSync('npm', ['install', '--no-save', '--no-audit', '--no-fund', ...tarballs], {
    cwd: dir,
    stdio: ['ignore', 'inherit', 'inherit'],
  });
  const smokePath = join(dir, 'smoke.mjs');
  writeFileSync(smokePath, smoke);
  execFileSync(process.execPath, [smokePath], { cwd: dir, stdio: ['ignore', 'inherit', 'inherit'] });
} catch (error) {
  console.error('verify-node-tarball: FAILED —', error?.message ?? error);
  process.exitCode = 1;
} finally {
  if (dir) rmSync(dir, { recursive: true, force: true });
}
