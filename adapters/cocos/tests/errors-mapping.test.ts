import { test } from 'node:test';
import assert from 'node:assert/strict';

import { LifecycleManager } from '../src/lifecycle.js';
import { MusterBoxError, isMusterBoxError, isMusterBoxErrorShape } from '../src/errors.js';
import { setFacadeName } from '../src/bridge.js';
import { installFacade, mockFacade } from './helpers.js';

const CONFIG = { gameId: 'cocos-test', environment: 'sandbox' as const };

/**
 * Every stable `code_str` the certified runtime can return (mirrors
 * `crates/musterbox-wasm/src/error.rs::WasmErrorCode::code_str`). The adapter
 * must surface each one verbatim as a `MusterBoxError` — no mapping, no
 * rewriting (ADR-081/090).
 */
const WASM_CODES: readonly string[] = [
  'initialization-failed',
  'not-running',
  'already-running',
  'invalid-config',
  'pipeline-full',
  'shutdown-timeout',
  'session-not-authenticated',
  'event-too-large',
  'invalid-event-payload',
  'transport-failed',
  'backend-rejected',
  'refresh-failed',
  'internal',
];

function withFacade(
  facade: ReturnType<typeof mockFacade>,
  run: (manager: LifecycleManager) => Promise<void> | void,
): Promise<void> {
  const { name, cleanup } = installFacade(facade);
  setFacadeName(name);
  const manager = new LifecycleManager();
  return Promise.resolve(run(manager)).finally(() => {
    manager.shutdown();
    cleanup();
  });
}

test('every runtime error code is surfaced verbatim as MusterBoxError', async () => {
  for (const code of WASM_CODES) {
    await withFacade(
      mockFacade({
        start: () => {
          throw { code, message: `boom-${code}` };
        },
      }),
      async (manager) => {
        await manager.initialize(CONFIG);
        assert.throws(
          () => manager.start(),
          (error: unknown) => {
            assert.ok(error instanceof MusterBoxError, `expected MusterBoxError for ${code}`);
            assert.equal((error as MusterBoxError).code, code);
            assert.equal((error as MusterBoxError).message, `boom-${code}`);
            assert.equal((error as MusterBoxError).name, 'MusterBoxError');
            assert.equal(isMusterBoxError(error), true, code);
            assert.equal(isMusterBoxErrorShape(error), true, code);
            return true;
          },
          code,
        );
      },
    );
  }
});

test('errors rejected by async SDK calls keep their code too', async () => {
  for (const code of WASM_CODES) {
    await withFacade(
      mockFacade({
        authenticate: async () => {
          throw { code, message: `async-${code}` };
        },
      }),
      async (manager) => {
        await manager.initialize(CONFIG);
        await assert.rejects(
          manager.authenticate('a', 'b'),
          (error: unknown) => {
            assert.equal((error as MusterBoxError).code, code);
            assert.equal(isMusterBoxError(error), true);
            return true;
          },
          code,
        );
      },
    );
  }
});

test('isMusterBoxError is false for the shape, plain objects, and non-errors', () => {
  assert.equal(isMusterBoxError({ code: 'x', message: 'y' }), false);
  assert.equal(isMusterBoxError(new Error('plain')), false);
  assert.equal(isMusterBoxError(null), false);
  assert.equal(isMusterBoxError('not-an-error'), false);
  assert.equal(isMusterBoxErrorShape({ code: 'x', message: 'y' }), true);
  assert.equal(isMusterBoxErrorShape(new MusterBoxError('x', 'y')), true);
});

test('an INTERNAL-wrapped throw keeps the wrapped code', async () => {
  await withFacade(
    mockFacade({
      start: () => {
        throw new Error('raw failure');
      },
    }),
    async (manager) => {
      await manager.initialize(CONFIG);
      assert.throws(() => manager.start(), (error: unknown) => {
        assert.equal((error as MusterBoxError).code, 'INTERNAL');
        return true;
      });
    },
  );
});
