import { test } from 'node:test';
import assert from 'node:assert/strict';

import {
  MusterBox,
  MusterBoxError,
  createMusterBox,
  SDK_NAME,
  SDK_VERSION,
} from '../src/index.js';

function makeMockBindings(overrides = {}) {
  const state = { initWasmCalls: 0, initConfig: null, submits: [] };
  const bindings = {
    initWasm: async () => {
      state.initWasmCalls += 1;
    },
    runtimeVersion: () => '1.0.0',
    initRuntime: (json) => {
      state.initConfig = json;
      return JSON.stringify({ initialized: true, state: 'uninitialized' });
    },
    startRuntime: () => JSON.stringify({ initialized: true, state: 'running', started: true }),
    authenticateRuntime: async () => JSON.stringify({ sessionId: 's1', gameId: 'game-1' }),
    getAccessTokenRuntime: () => 'access-token-1',
    refreshRuntime: async () => JSON.stringify({ initialized: true, state: 'running' }),
    logoutRuntime: async () => JSON.stringify({ initialized: true, state: 'stopped', authenticated: false }),
    submitEventRuntime: (kind, payloadJson) => {
      state.submits.push([kind, payloadJson]);
      return JSON.stringify({ accepted: true });
    },
    tickRuntime: () => JSON.stringify({ commands_processed: 0, events_emitted: 0, has_more_work: false }),
    pollEventsRuntime: () => JSON.stringify([]),
    getStatusRuntime: () => JSON.stringify({ initialized: true, started: true }),
    getDiagnosticsRuntime: () => JSON.stringify({ sdk_version: '1.0.0', platform: { runtime: 'browser' } }),
    shutdownRuntime: () => null,
    flushRuntime: async () => {},
    ...overrides,
  };
  return { bindings, state };
}

async function withBox(overrides, fn) {
  const { bindings, state } = makeMockBindings(overrides);
  const box = new MusterBox({ gameId: 'game-1' }, bindings);
  try {
    await fn(box, state, bindings);
  } finally {
    box.shutdown();
  }
}

function okResponse(body) {
  return new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } });
}

function errResponse(status, body) {
  return new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });
}

/** Build a box configured for the generic Game SDK integration endpoints. */
async function withIntegrationBox({ fetchImpl, overrides, config }, fn) {
  const { bindings } = makeMockBindings(overrides);
  const box = new MusterBox(
    { gameId: 'game-1', gameKey: 'mbsk_sandbox_abc', baseUrl: 'https://api.example.com/api/v1', ...config },
    bindings,
    { fetch: fetchImpl },
  );
  try {
    await box.init();
    box.start();
    await fn(box);
  } finally {
    box.shutdown();
  }
}

test('package identity', () => {
  assert.equal(SDK_NAME, 'musterbox-sdk-js');
  assert.equal(SDK_VERSION, '1.0.0');
});

test('constructor rejects non-object config', () => {
  assert.throws(() => new MusterBox(null), MusterBoxError);
  assert.throws(() => new MusterBox('config'), MusterBoxError);
});

test('singleton: second live instance is rejected', async () => {
  const { bindings } = makeMockBindings();
  const first = new MusterBox({ gameId: 'g' }, bindings);
  try {
    assert.throws(() => new MusterBox({ gameId: 'g' }, bindings), MusterBoxError);
    assert.equal(
      (() => {
        try {
          new MusterBox({ gameId: 'g' }, bindings);
        } catch (error) {
          return error.code;
        }
      })(),
      'ALREADY_INITIALIZED',
    );
  } finally {
    first.shutdown();
  }
});

test('init loads the wasm module once and forwards camelCase config JSON', async () => {
  await withBox(undefined, async (box, state, bindings) => {
    const status = await box.init();
    assert.equal(state.initWasmCalls, 1);
    assert.equal(state.initConfig, JSON.stringify({ gameId: 'game-1' }));
    assert.equal(status.initialized, true);
    const again = await box.init();
    assert.equal(state.initWasmCalls, 1, 'init must be idempotent');
    assert.equal(again.initialized, true);
  });
});

test('start requires init first', async () => {
  const { bindings } = makeMockBindings();
  const box = new MusterBox({ gameId: 'g' }, bindings);
  try {
    assert.throws(() => box.start(), (error) => error.code === 'NOT_INITIALIZED');
    await box.init();
    const status = box.start();
    assert.equal(status.state, 'running');
    assert.equal(status.started, true);
  } finally {
    box.shutdown();
  }
});

test('authenticate parses the session JSON string', async () => {
  await withBox(undefined, async (box) => {
    await box.init();
    const session = await box.authenticate('player@example.com', 'hunter2');
    assert.equal(session.sessionId, 's1');
  });
});

test('authenticate validates argument types', async () => {
  await withBox(undefined, async (box) => {
    await box.init();
    await assert.rejects(box.authenticate(1, 'x'), MusterBoxError);
  });
});

test('getAccessToken returns the session access token after authenticate', async () => {
  await withBox(undefined, async (box) => {
    await box.init();
    await box.authenticate('player@example.com', 'hunter2');
    assert.equal(box.getAccessToken(), 'access-token-1');
  });
});

test('getAccessToken maps an unauthenticated runtime to a session error', async () => {
  const { bindings } = makeMockBindings();
  bindings.getAccessTokenRuntime = () => {
    throw JSON.stringify({ code: 'session-not-authenticated', message: 'no session' });
  };
  const box = new MusterBox({ gameId: 'g' }, bindings);
  try {
    await box.init();
    await box.start();
    assert.throws(() => box.getAccessToken(), MusterBoxError);
  } finally {
    box.shutdown();
  }
});

test('openSession calls the generic Game SDK endpoint with bearer + game key and returns Match context', async () => {
  const calls = [];
  const fetchImpl = async (url, init) => {
    calls.push({ url, init });
    return okResponse({
      sessionId: 'sess-1',
      token: 'mbst_sandbox_1',
      expiresAt: '3026-01-01T00:00:00.000Z',
      context: { tournamentId: 't-1', matchId: 42, participantId: 7, slot: 1 },
    });
  };
  await withIntegrationBox({ fetchImpl }, async (box) => {
    const session = await box.openSession({ environment: 'sandbox', matchId: 42 });
    assert.equal(session.sessionId, 'sess-1');
    assert.equal(session.context.slot, 1);
    assert.equal(session.context.tournamentId, 't-1');
  });
  assert.equal(calls.length, 1);
  assert.equal(calls[0].url, 'https://api.example.com/api/v1/game-sdk/game-1/sessions');
  assert.equal(calls[0].init.method, 'POST');
  const headers = { ...calls[0].init.headers };
  assert.equal(headers.authorization, 'Bearer access-token-1');
  assert.equal(headers['x-game-key'], 'mbsk_sandbox_abc');
  assert.deepEqual(JSON.parse(calls[0].init.body), { environment: 'sandbox', matchId: 42 });
});

test('openSession requires a gameKey and a live session', async () => {
  // No gameKey configured.
  const { bindings } = makeMockBindings();
  const boxNoKey = new MusterBox({ gameId: 'g', baseUrl: 'https://api.example.com/api/v1' }, bindings, {
    fetch: async () => okResponse({}),
  });
  try {
    await boxNoKey.init();
    boxNoKey.start();
    await assert.rejects(boxNoKey.openSession({ environment: 'sandbox', matchId: 1 }), (e) => e.code === 'INVALID_CONFIG');
  } finally {
    boxNoKey.shutdown();
  }
  // Authenticated requirement: bindings throw the session-not-authenticated shape.
  const bindings2 = makeMockBindings({
    getAccessTokenRuntime: () => {
      throw JSON.stringify({ code: 'session-not-authenticated', message: 'no session' });
    },
  }).bindings;
  const boxNoSession = new MusterBox(
    { gameId: 'g', gameKey: 'k', baseUrl: 'https://api.example.com/api/v1' },
    bindings2,
    { fetch: async () => okResponse({}) },
  );
  try {
    await boxNoSession.init();
    boxNoSession.start();
    await assert.rejects(boxNoSession.openSession({ environment: 'sandbox', matchId: 1 }), (e) => e.code === 'session-not-authenticated');
  } finally {
    boxNoSession.shutdown();
  }
});

test('submitResult posts the generic claim and maps the platform decision', async () => {
  const calls = [];
  const fetchImpl = async (url, init) => {
    calls.push({ url, init });
    return okResponse({ decision: 'pending', matchId: 42, tournamentId: 't-1', reason: 'Awaiting opponent claim', claimCount: 1 });
  };
  await withIntegrationBox({ fetchImpl }, async (box) => {
    const decision = await box.submitResult({
      environment: 'sandbox',
      matchId: 42,
      sessionToken: 'mbst_sandbox_xyz',
      outcome: 'PLAYER_A_WIN',
      boardHash: 'abc123',
    });
    assert.equal(decision.decision, 'pending');
  });
  assert.equal(calls[0].url, 'https://api.example.com/api/v1/game-sdk/game-1/results');
  const headers = { ...calls[0].init.headers };
  assert.equal(headers['x-session-token'], 'mbst_sandbox_xyz');
  assert.equal(headers['x-game-key'], 'mbsk_sandbox_abc');
  assert.deepEqual(JSON.parse(calls[0].init.body), {
    environment: 'sandbox',
    matchId: 42,
    outcome: 'PLAYER_A_WIN',
    boardHash: 'abc123',
  });
});

test('submitResult rejects a non-generic outcome vocabulary', async () => {
  await withIntegrationBox({ fetchImpl: async () => okResponse({}) }, async (box) => {
    await assert.rejects(
      box.submitResult({ environment: 'sandbox', matchId: 42, sessionToken: 't', outcome: 'X_WON' }),
      (e) => e.code === 'INVALID_ARGUMENT',
    );
  });
});

test('platform 4xx errors map to typed SDK errors with the platform code', async () => {
  let box;
  const { bindings } = makeMockBindings();
  box = new MusterBox(
    { gameId: 'game-1', gameKey: 'k', baseUrl: 'https://api.example.com/api/v1' },
    bindings,
    { fetch: async () => errResponse(401, { code: 'ERR_INVALID_CREDENTIALS', message: 'bad key' }) },
  );
  try {
    await box.init();
    box.start();
    await assert.rejects(box.openSession({ environment: 'sandbox', matchId: 1 }), (e) => {
      return e instanceof MusterBoxError && e.code === 'ERR_INVALID_CREDENTIALS';
    });
  } finally {
    box.shutdown();
  }
});

test('network failures surface as NETWORK_ERROR, not INTERNAL', async () => {
  const { bindings } = makeMockBindings();
  const box = new MusterBox(
    { gameId: 'game-1', gameKey: 'k', baseUrl: 'https://api.example.com/api/v1' },
    bindings,
    { fetch: async () => { throw new TypeError('fetch failed'); } },
  );
  try {
    await box.init();
    box.start();
    await assert.rejects(box.openSession({ environment: 'sandbox', matchId: 1 }), (e) => e.code === 'NETWORK_ERROR');
  } finally {
    box.shutdown();
  }
});

test('submitEvent serializes object payloads and passes strings through', async () => {
  await withBox(undefined, async (box, state) => {
    await box.init();
    box.submitEvent('score', { points: 10 });
    assert.deepEqual(state.submits.at(-1), ['score', '{"points":10}']);
    box.submitEvent('raw', '{"a":1}');
    assert.deepEqual(state.submits.at(-1), ['raw', '{"a":1}']);
    assert.throws(() => box.submitEvent('', {}), (error) => error.code === 'INVALID_ARGUMENT');
  });
});

test('tick requires started runtime', async () => {
  await withBox(undefined, async (box) => {
    await box.init();
    assert.throws(() => box.tick(), (error) => error.code === 'NOT_STARTED');
    box.start();
    const result = box.tick();
    assert.equal(result.commands_processed, 0);
    assert.equal(result.has_more_work, false);
  });
});

test('pollEvents returns an array and falls back to [] on garbage', async () => {
  await withBox(
    {
      pollEventsRuntime: () => 'not json',
    },
    async (box) => {
      await box.init();
      assert.deepEqual(box.pollEvents(5), []);
    },
  );
  await withBox(undefined, async (box) => {
    await box.init();
    assert.deepEqual(box.pollEvents(10), []);
  });
});

test('getStatus / getDiagnostics return parsed objects', async () => {
  await withBox(undefined, async (box) => {
    await box.init();
    assert.equal(box.getStatus().started, true);
    assert.equal(box.getDiagnostics().sdk_version, '1.0.0');
  });
});

test('errors thrown as {code,message} JSON strings become MusterBoxError', async () => {
  await withBox(
    {
      initRuntime: () => {
        throw JSON.stringify({ code: 'INVALID_CONFIG', message: 'bad game id' });
      },
    },
    async (box) => {
      await assert.rejects(box.init(), (error) => {
        assert.ok(error instanceof MusterBoxError);
        assert.equal(error.code, 'INVALID_CONFIG');
        assert.equal(error.message, 'bad game id');
        return true;
      });
    },
  );
});

test('non-JSON thrown values become INTERNAL errors', async () => {
  await withBox(
    {
      initRuntime: () => {
        throw 'boom';
      },
    },
    async (box) => {
      await assert.rejects(box.init(), (error) => error.code === 'INTERNAL');
    },
  );
});

test('shutdown clears the singleton so a new runtime can start', async () => {
  const { bindings } = makeMockBindings();
  const first = new MusterBox({ gameId: 'g' }, bindings);
  await first.init();
  first.shutdown();
  const second = new MusterBox({ gameId: 'g' }, bindings);
  await second.init();
  assert.equal(second.getStatus().started, true);
  second.shutdown();
});

test('createMusterBox loads and initializes in one call', async () => {
  const { bindings, state } = makeMockBindings();
  const box = await createMusterBox({ gameId: 'g' }, bindings);
  try {
    assert.equal(state.initWasmCalls, 1);
    assert.equal(box.getStatus().started, true);
  } finally {
    box.shutdown();
  }
});

test('failed init releases the singleton so a new runtime can be created', async () => {
  const failing = makeMockBindings({
    initRuntime: () => {
      throw JSON.stringify({ code: 'INVALID_CONFIG', message: 'bad config' });
    },
  });
  await assert.rejects(() => createMusterBox({ gameId: 'g' }, failing.bindings), {
    name: 'MusterBoxError',
    code: 'INVALID_CONFIG',
  });

  const { bindings } = makeMockBindings();
  const box = await createMusterBox({ gameId: 'g' }, bindings);
  try {
    assert.equal(box.getStatus().started, true);
  } finally {
    box.shutdown();
  }
});

test('flush drains pending async work', async () => {
  await withBox(undefined, async (box) => {
    await box.init();
    await box.flush();
  });
});
