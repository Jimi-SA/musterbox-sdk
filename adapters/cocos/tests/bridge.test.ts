import { test } from 'node:test';
import assert from 'node:assert/strict';

import {
  DEFAULT_FACADE_NAME,
  discoverFacade,
  getFacadeName,
  isFacadeAvailable,
  setFacadeName,
  callSync,
  callAsync,
  parseJsonString,
  raise,
  toPayloadJson,
} from '../src/bridge.js';
import { MusterBoxError } from '../src/errors.js';
import { mockFacade } from './helpers.js';

test('discoverFacade resolves the facade installed under the default name', () => {
  const facade = mockFacade();
  (globalThis as unknown as Record<string, unknown>)[DEFAULT_FACADE_NAME] = facade;
  try {
    assert.equal(getFacadeName(), DEFAULT_FACADE_NAME);
    assert.equal(isFacadeAvailable(), true);
    assert.equal(discoverFacade(), facade);
  } finally {
    delete (globalThis as unknown as Record<string, unknown>)[DEFAULT_FACADE_NAME];
  }
});

test('discoverFacade throws NOT_AVAILABLE when no facade is present', () => {
  assert.equal(isFacadeAvailable(), false);
  assert.throws(() => discoverFacade(), (error: unknown) => {
    assert.ok(error instanceof MusterBoxError);
    assert.equal((error as MusterBoxError).code, 'NOT_AVAILABLE');
    return true;
  });
});

test('setFacadeName redirects discovery', () => {
  const name = 'CustomFacade';
  const facade = mockFacade();
  const prev = getFacadeName();
  try {
    setFacadeName(name);
    (globalThis as unknown as Record<string, unknown>)[name] = facade;
    assert.equal(isFacadeAvailable(), true);
    assert.equal(discoverFacade(), facade);
  } finally {
    setFacadeName(prev);
    delete (globalThis as unknown as Record<string, unknown>)[name];
  }
});

test('callSync converts thrown error-shape objects into MusterBoxError', () => {
  assert.throws(
    () => callSync(() => {
      throw { code: 'INVALID_CONFIG', message: 'bad config' };
    }),
    (error: unknown) => {
      assert.ok(error instanceof MusterBoxError);
      assert.equal((error as MusterBoxError).code, 'INVALID_CONFIG');
      assert.equal((error as MusterBoxError).message, 'bad config');
      return true;
    },
  );
});

test('callSync converts a thrown JSON-string error into MusterBoxError', () => {
  assert.throws(
    () => callSync(() => {
      throw JSON.stringify({ code: 'INTERNAL', message: 'boom' });
    }),
    (error: unknown) => {
      assert.ok(error instanceof MusterBoxError);
      assert.equal((error as MusterBoxError).code, 'INTERNAL');
      return true;
    },
  );
});

test('callSync wraps non-shape throws as INTERNAL', () => {
  assert.throws(
    () => callSync(() => {
      throw new Error('plain');
    }),
    (error: unknown) => {
      assert.ok(error instanceof MusterBoxError);
      assert.equal((error as MusterBoxError).code, 'INTERNAL');
      return true;
    },
  );
});

test('callAsync preserves rejections as MusterBoxError', async () => {
  await assert.rejects(
    callAsync(async () => {
      throw { code: 'SESSION_EXPIRED', message: 'expired' };
    }),
    (error: unknown) => {
      assert.equal((error as MusterBoxError).code, 'SESSION_EXPIRED');
      return true;
    },
  );
});

test('parseJsonString parses JSON strings and passes objects through', () => {
  assert.deepEqual(parseJsonString('{"a":1}', null), { a: 1 });
  assert.equal(parseJsonString(undefined, 'fallback'), 'fallback');
  assert.deepEqual(parseJsonString({ a: 1 }, null), { a: 1 });
  assert.equal(parseJsonString('not-json', 'fallback'), 'fallback');
});

test('toPayloadJson serializes objects and passes strings through', () => {
  assert.equal(toPayloadJson({ value: 1 }), '{"value":1}');
  assert.equal(toPayloadJson('{"x":2}'), '{"x":2}');
  assert.equal(toPayloadJson(null), 'null');
});

test('raise() is a never function for type-narrowing callers', () => {
  const captured = (() => {
    try {
      raise({ code: 'X', message: 'y' });
    } catch (error) {
      return error;
    }
    return null;
  })();
  assert.ok(captured instanceof MusterBoxError);
  assert.equal((captured as MusterBoxError).code, 'X');
});
