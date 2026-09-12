import { test } from 'node:test';
import assert from 'node:assert/strict';

import { LifecycleManager } from '../src/lifecycle.js';
import { EventDispatcher } from '../src/events.js';
import { MusterBoxError } from '../src/errors.js';
import { setFacadeName } from '../src/bridge.js';
import { installFacade, mockFacade, STATUS_RUNNING } from './helpers.js';

const CONFIG = { gameId: 'cocos-test', environment: 'sandbox' as const };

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

test('initialize is idempotent while alive', async () => {
  let creates = 0;
  await withFacade(
    mockFacade({
      create: async (configJson) => {
        creates += 1;
        return JSON.stringify({ initialized: true, environment: JSON.parse(configJson).environment });
      },
    }),
    async (manager) => {
      const first = await manager.initialize(CONFIG);
      // The idempotent path returns getStatus(), not the create result.
      const second = await manager.initialize(CONFIG);
      assert.equal(creates, 1);
      assert.equal(first.environment, 'sandbox');
      assert.equal(second.state, 'running');
      assert.equal(manager.isReady, true);
    },
  );
});

test('start then submitEvent flows through the facade', async () => {
  await withFacade(
    mockFacade({
      start: () => JSON.stringify({ initialized: true, state: 'running', started: true }),
      submitEvent: (kind, payload) => {
        assert.equal(kind, 'score');
        assert.equal(payload, '{"points":10}');
        return JSON.stringify({ accepted: true });
      },
    }),
    async (manager) => {
      await manager.initialize(CONFIG);
      manager.start();
      assert.equal(manager.isStarted, true);
      assert.deepEqual(manager.submitEvent('score', { points: 10 }), { accepted: true });
    },
  );
});

test('submitEvent forwards a pre-serialized JSON string payload untouched', async () => {
  let payload: string | undefined;
  await withFacade(
    mockFacade({
      submitEvent: (_kind, p) => {
        payload = p;
        return JSON.stringify({ accepted: true });
      },
    }),
    async (manager) => {
      await manager.initialize(CONFIG);
      manager.submitEvent('e', '{"raw":true}');
      assert.equal(payload, '{"raw":true}');
    },
  );
});

test('authenticate resolves to session data', async () => {
  await withFacade(
    mockFacade({
      authenticate: async (identifier, password) => {
        assert.equal(identifier, 'a@b.c');
        assert.equal(password, 'pw');
        return JSON.stringify({ sessionId: 'sess-9', gameId: 'g', accessTokenExpiresAtMs: 1, refreshTokenExpiresAtMs: 2, issuedAtMs: 3 });
      },
    }),
    async (manager) => {
      await manager.initialize(CONFIG);
      const session = await manager.authenticate('a@b.c', 'pw');
      assert.equal(session.sessionId, 'sess-9');
    },
  );
});

test('refresh and logout relay status', async () => {
  await withFacade(
    mockFacade(),
    async (manager) => {
      await manager.initialize(CONFIG);
      const refreshed = await manager.refresh();
      assert.equal(refreshed.state, 'running');
      const loggedOut = await manager.logout();
      assert.equal(loggedOut.state, 'stopped');
      assert.equal(loggedOut.authenticated, false);
    },
  );
});

test('pollEvents returns only arrays', async () => {
  const event = { deliveryClass: 'operational', emittedAtMs: 1, event: { Lifecycle: { message: 'sdk-started' } } };
  await withFacade(
    mockFacade({
      pollEvents: () => JSON.stringify([event, event]),
    }),
    async (manager) => {
      await manager.initialize(CONFIG);
      const events = manager.pollEvents(5);
      assert.equal(events.length, 2);
      assert.equal(events[0].deliveryClass, 'operational');
    },
  );
});

test('pollEvents guards a non-array response', async () => {
  await withFacade(
    mockFacade({
      pollEvents: () => '{}',
    }),
    async (manager) => {
      await manager.initialize(CONFIG);
      assert.deepEqual(manager.pollEvents(5), []);
    },
  );
});

test('getStatus/getDiagnostics relay SDK JSON verbatim', async () => {
  await withFacade(
    mockFacade(),
    async (manager) => {
      await manager.initialize(CONFIG);
      const status = manager.getStatus();
      assert.equal(status.state, 'running');
      assert.equal(manager.getDiagnostics().sdk_version, '1.0.0');
    },
  );
});

test('getSessionStatus projects authenticated/session/state from runtime status', async () => {
  const session = {
    sessionId: 'sess-9',
    gameId: 'g',
    accessTokenExpiresAtMs: 1,
    refreshTokenExpiresAtMs: 2,
    issuedAtMs: 3,
  };
  await withFacade(
    mockFacade({
      getStatus: () =>
        JSON.stringify({
          ...JSON.parse(STATUS_RUNNING),
          authenticated: true,
          session,
        }),
    }),
    async (manager) => {
      await manager.initialize(CONFIG);
      const projected = manager.getSessionStatus();
      assert.equal(projected.authenticated, true);
      assert.deepEqual(projected.session, session);
      assert.equal(projected.state, 'running');
    },
  );
});

test('getSessionStatus reflects an unauthenticated runtime with no session', async () => {
  await withFacade(
    mockFacade(),
    async (manager) => {
      await manager.initialize(CONFIG);
      const projected = manager.getSessionStatus();
      assert.equal(projected.authenticated, false);
      assert.equal(projected.session, null);
      assert.equal(projected.state, 'running');
    },
  );
});

test('getSessionStatus throws NOT_INITIALIZED before initialize', () => {
  withFacade(mockFacade(), (manager) => {
    assert.throws(() => manager.getSessionStatus(), (error: unknown) => {
      assert.equal((error as MusterBoxError).code, 'NOT_INITIALIZED');
      return true;
    });
  });
});

test('tick requires the runtime to be started', async () => {
  await withFacade(
    mockFacade(),
    async (manager) => {
      await manager.initialize(CONFIG);
      assert.throws(() => manager.tick(), (error: unknown) => {
        assert.equal((error as MusterBoxError).code, 'NOT_STARTED');
        return true;
      });
    },
  );
});

test('uninitialized manager throws NOT_INITIALIZED on use', async () => {
  await withFacade(
    mockFacade(),
    (manager) => {
      assert.throws(() => manager.start(), (error: unknown) => {
        assert.equal((error as MusterBoxError).code, 'NOT_INITIALIZED');
        return true;
      });
      assert.throws(() => manager.submitEvent('e', {}), (error: unknown) => {
        assert.equal((error as MusterBoxError).code, 'NOT_INITIALIZED');
        return true;
      });
      assert.throws(() => manager.getStatus(), (error: unknown) => {
        assert.equal((error as MusterBoxError).code, 'NOT_INITIALIZED');
        return true;
      });
      assert.throws(() => manager.pollEvents(), (error: unknown) => {
        assert.equal((error as MusterBoxError).code, 'NOT_INITIALIZED');
        return true;
      });
    },
  );
});

test('shutdown is idempotent and releases the manager flags', async () => {
  const calls: string[] = [];
  await withFacade(
    mockFacade({
      shutdown: () => {
        calls.push('shutdown');
      },
    }),
    async (manager) => {
      await manager.initialize(CONFIG);
      manager.shutdown();
      manager.shutdown();
      assert.equal(calls.length, 1);
      assert.equal(manager.isReady, false);
      assert.equal(manager.isStarted, false);
    },
  );
});

test('SDK rejections propagate as typed MusterBoxError through async calls', async () => {
  await withFacade(
    mockFacade({
      authenticate: async () => {
        throw { code: 'AUTH_REJECTED', message: 'bad credentials' };
      },
    }),
    async (manager) => {
      await manager.initialize(CONFIG);
      await assert.rejects(manager.authenticate('a', 'b'), (error: unknown) => {
        assert.equal((error as MusterBoxError).code, 'AUTH_REJECTED');
        return true;
      });
    },
  );
});

test('tick relays the SDK tick result', async () => {
  await withFacade(
    mockFacade(),
    async (manager) => {
      await manager.initialize(CONFIG);
      manager.start();
      const result = manager.tick();
      assert.equal(result.commands_processed, 0);
      assert.equal(result.has_more_work, false);
    },
  );
});

test('flush awaits the facade flush', async () => {
  let flushed = 0;
  await withFacade(
    mockFacade({
      flush: async () => {
        flushed += 1;
      },
    }),
    async (manager) => {
      await manager.initialize(CONFIG);
      await manager.flush();
      assert.equal(flushed, 1);
    },
  );
});

// Models the demo flow end-to-end (initialize -> start -> submit -> per-frame
// drain -> listener). Mirrors the wasm runtime's contract where submitEvent
// pushes an `event-queued` SdkEvent into the outbox synchronously and
// pollEvents removes drained events. This guards the design decision that
// consumers subscribe via `on()` (as the demo does); a manual pollEvents after
// the frame's drain legitimately returns nothing.
test('demo flow: per-frame drain forwards to listeners and empties the outbox', async () => {
  const outbox: Array<{ deliveryClass: string; emittedAtMs: number; event: unknown }> = [];
  await withFacade(
    mockFacade({
      submitEvent: (_kind, _payload) => {
        outbox.push({
          deliveryClass: 'critical',
          emittedAtMs: 1,
          event: { Lifecycle: { message: 'event-queued' } },
        });
        return JSON.stringify({ accepted: true });
      },
      pollEvents: (maximum) => JSON.stringify(outbox.splice(0, maximum)),
    }),
    async (manager) => {
      await manager.initialize(CONFIG);
      manager.start();

      const dispatcher = new EventDispatcher();
      const received = new Array<{ deliveryClass: string }>();
      dispatcher.on('*', (event) => received.push(event));
      manager.submitEvent('cocos_demo_start', { value: 1 });

      const drained = dispatcher.drain((maximum) => manager.pollEvents(maximum), 10);
      assert.equal(drained, 1);
      assert.equal(received.length, 1);
      assert.equal(received[0].deliveryClass, 'critical');

      // The outbox is now empty: a later pollEvents returns nothing.
      assert.deepEqual(manager.pollEvents(10), []);
    },
  );
});
