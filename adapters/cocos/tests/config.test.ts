import { test } from 'node:test';
import assert from 'node:assert/strict';

import { forwardConfig } from '../src/config.js';

test('forwardConfig returns the config object verbatim (no defaults, no mutation)', () => {
  const config = { gameId: 'game-1', environment: 'sandbox' as const };
  assert.equal(forwardConfig(config), config);
  assert.deepEqual(forwardConfig(config), config);
});

test('forwardConfig passes SDK-shaped configs through without validation logic', () => {
  const config = {
    gameId: 'game-1',
    credentialStore: 'localStorage' as const,
    eventQueueCapacity: 500,
    refreshThresholdPercent: 80,
  };
  const result = forwardConfig(config);
  assert.equal(result, config);
  assert.equal(result.credentialStore, 'localStorage');
});
