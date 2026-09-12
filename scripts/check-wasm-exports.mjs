// check-wasm-exports.mjs — Assert the frozen WASM export surface (ADR-086).
//
// The 13 exports below are the JavaScript ABI contract mirrored by
// packages/sdk-js and packages/sdk-ts. Any addition/removal/rename here must be
// reflected on all three sides or the WASM artifact gate fails.
//
// Usage: node scripts/check-wasm-exports.mjs <path-to.wasm>

import { readFile } from 'node:fs/promises';

const EXPECTED_EXPORTS = [
  'version',
  'init',
  'start',
  'authenticate',
  'refresh',
  'logout',
  'submit_event',
  'tick',
  'poll_events',
  'get_status',
  'get_diagnostics',
  'shutdown',
  'flush',
];

const path = process.argv[2];
if (!path) {
  console.error('usage: node scripts/check-wasm-exports.mjs <path-to.wasm>');
  process.exit(2);
}

const bytes = await readFile(path);
const module = new WebAssembly.Module(bytes);
const names = new Set(WebAssembly.Module.exports(module).map((e) => e.name));

const missing = EXPECTED_EXPORTS.filter((name) => !names.has(name));
if (missing.length > 0) {
  console.error(`FAIL: missing WASM exports: ${missing.join(', ')}`);
  process.exit(1);
}

console.log(`OK: ${EXPECTED_EXPORTS.length} expected WASM exports present`);
