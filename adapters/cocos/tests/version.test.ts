import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { SDK_VERSION } from '../src/version.js';

// Compiled tests live at `<root>/build-tests/tests/*.test.js`, so the adapter
// root is two levels up from this file.
const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const PACKAGE_JSON = JSON.parse(readFileSync(join(ROOT, 'package.json'), 'utf8')) as {
  version: string;
};

test('SDK_VERSION matches package.json version (single source of truth)', () => {
  assert.equal(SDK_VERSION, PACKAGE_JSON.version);
});

test('SDK_VERSION is a stable semver string', () => {
  assert.match(SDK_VERSION, /^\d+\.\d+\.\d+$/);
});
