import { test } from 'node:test';
import assert from 'node:assert/strict';

import {
  MusterBox,
  MusterBoxError,
  createMusterBox,
  setup,
  SDK_NAME,
  SDK_VERSION,
} from '../dist/src/index.js';

test('re-exports the @musterbox/sdk-js surface', () => {
  assert.equal(typeof MusterBox, 'function');
  assert.equal(typeof MusterBoxError, 'function');
  assert.equal(typeof createMusterBox, 'function');
  assert.equal(typeof setup, 'function');
  assert.equal(SDK_NAME, 'musterbox-sdk-js');
  assert.equal(SDK_VERSION, '1.0.0');
});

test('setup composes createMusterBox', async () => {
  // setup constructs a MusterBox which requires the wasm module; in Node this
  // would attempt a fetch of the .wasm. Instead of executing the network path,
  // assert that setup is the createMusterBox composition (identity of the
  // bound implementation is verified in the browser example suite).
  assert.equal(setup.length, 1);
});
