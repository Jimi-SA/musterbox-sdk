// boundary.test.ts — library-level boundary enforcement (ADR-090).
//
// Complements scripts/check-sdk-boundaries.sh: asserts the adapter's own
// source tree contains no networking, no backend endpoint literals, no
// credential storage access, no purchase tokens, and no direct dependency on
// the wasm runtime — the SDK is reached only through the facade seam
// (window.MusterBoxWeb). The adapter is self-contained (types are inlined in
// src/types.ts and guarded against drift by tests/types.compat.ts), so the only
// external import allowed is the Cocos engine `cc` module.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const SRC = join(import.meta.dirname, '..', '..', 'src');

function sourceFiles(): string[] {
  return readdirSync(SRC)
    .filter((file) => file.endsWith('.ts'))
    .map((file) => join(SRC, file));
}

function stripComments(source: string): string {
  // Remove line comments and block comments so documentation prose about the
  // boundary cannot trip the assertions.
  return source
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/(^|[^:])\/\/.*$/gm, '$1');
}

const BANNED_PATTERNS: Array<[string, RegExp]> = [
  ['networking (fetch/XHR/WebSocket/sendBeacon)', /fetch\s*\(|XMLHttpRequest|new\s+WebSocket|navigator\.sendBeacon/],
  ['credential storage access', /\b(?:local|session)Storage\s*\.|(?:window|globalThis|self)\.(?:local|session)Storage|document\.cookie/],
  ['backend endpoint literals', /https?:\/\/(?!example\.com|localhost|127\.0\.0\.1)|api\/v1|\/security|\/wallet|\/health/],
  ['purchase tokens', /pin-session|x-secure-session|security\/events/],
];

const ALLOWED_IMPORTS = new Set([
  'cc',
]);

test('adapter source contains no banned networking/storage/endpoint patterns', () => {
  for (const file of sourceFiles()) {
    const source = stripComments(readFileSync(file, 'utf8'));
    for (const [label, pattern] of BANNED_PATTERNS) {
      const match = pattern.exec(source);
      assert.equal(
        match,
        null,
        `${file} matches banned pattern "${label}"${match ? `: ${JSON.stringify(match[0])}` : ''}`,
      );
    }
  }
});

test('adapter reaches the SDK only through the facade seam or the typed surface', () => {
  for (const file of sourceFiles()) {
    const source = stripComments(readFileSync(file, 'utf8'));
    for (const match of source.matchAll(/import(?:[^'"]*?)['"]([^'"]+)['"]/g)) {
      const specifier = match[1];
      if (specifier.startsWith('.') || ALLOWED_IMPORTS.has(specifier)) {
        continue;
      }
      assert.fail(`${file} imports disallowed specifier "${specifier}"`);
    }
  }
});

test('no source file directly imports the wasm runtime', () => {
  const source = sourceFiles().map((file) => readFileSync(file, 'utf8')).join('\n');
  assert.doesNotMatch(source, /@musterbox\/sdk-wasm|musterbox_wasm/);
});

test('the only runtime-facing bridge is the facade contract', () => {
  const bridge = readFileSync(join(SRC, 'bridge.ts'), 'utf8');
  assert.match(bridge, /MusterBoxWeb/);
  assert.doesNotMatch(stripComments(bridge), /reqwest|tokio|musterbox_ffi|musterbox-sdk/);
});
