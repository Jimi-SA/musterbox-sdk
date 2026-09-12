import { test } from 'node:test';
import assert from 'node:assert/strict';

import {
  CATCH_ALL,
  EventDispatcher,
  commandPayload,
  getSdkEventTag,
  isCommandProcessed,
  isKnownTag,
  isTimerExecuted,
  timerTag,
  toPayload,
} from '../src/events.js';
import type { SdkEvent } from '../src/types.js';

const PLAIN = (tag: string): SdkEvent => ({
  deliveryClass: 'critical',
  emittedAtMs: 1,
  event: tag,
});

const COMMAND_STRING: SdkEvent = {
  deliveryClass: 'operational',
  emittedAtMs: 2,
  event: 'command-processed:{"type":"score","payload":{"points":10},"emittedAtMs":5}',
};

const COMMAND_OBJECT: SdkEvent = {
  deliveryClass: 'operational',
  emittedAtMs: 3,
  event: { type: 'score', payload: { points: 10 }, emittedAtMs: 5 },
};

const TIMER: SdkEvent = {
  deliveryClass: 'diagnostic',
  emittedAtMs: 4,
  event: 'timer-executed:boss',
};

test('getSdkEventTag returns plain tags verbatim', () => {
  for (const tag of ['sdk-starting', 'sdk-started', 'configuration-accepted', 'sdk-stopping', 'sdk-stopped']) {
    assert.equal(getSdkEventTag(PLAIN(tag)), tag);
  }
  for (const tag of ['session-opened', 'session-refreshed', 'session-closed', 'session-logout-failed']) {
    assert.equal(getSdkEventTag(PLAIN(tag)), tag);
  }
  assert.equal(getSdkEventTag(PLAIN('event-queued')), 'event-queued');
});

test('getSdkEventTag splits prefixed payloads on the known prefixes only', () => {
  assert.equal(getSdkEventTag(COMMAND_STRING), 'command-processed');
  assert.equal(getSdkEventTag(COMMAND_OBJECT), 'command-processed');
  assert.equal(getSdkEventTag(TIMER), 'timer-executed');
});

test('getSdkEventTag does not split arbitrary colon strings', () => {
  assert.equal(getSdkEventTag(PLAIN('some:value')), 'some:value');
});

test('getSdkEventTag returns empty string for unrecognized payload shapes', () => {
  assert.equal(getSdkEventTag({ deliveryClass: 'critical', emittedAtMs: 1, event: 42 }), '');
  assert.equal(getSdkEventTag({ deliveryClass: 'critical', emittedAtMs: 1, event: null }), '');
  assert.equal(getSdkEventTag({ deliveryClass: 'critical', emittedAtMs: 1, event: {} }), '');
});

test('isCommandProcessed recognizes the string and object forms', () => {
  assert.equal(isCommandProcessed(COMMAND_STRING), true);
  assert.equal(isCommandProcessed(COMMAND_OBJECT), true);
  assert.equal(isCommandProcessed(TIMER), false);
  assert.equal(isCommandProcessed(PLAIN('session-opened')), false);
});

test('commandPayload decodes the echoed envelope from both forms', () => {
  assert.deepEqual(commandPayload(COMMAND_STRING), { type: 'score', payload: { points: 10 }, emittedAtMs: 5 });
  assert.deepEqual(commandPayload(COMMAND_OBJECT), { type: 'score', payload: { points: 10 }, emittedAtMs: 5 });
});

test('commandPayload tolerates malformed echoed JSON', () => {
  const bad: SdkEvent = { deliveryClass: 'operational', emittedAtMs: 1, event: 'command-processed:{nope' };
  const wrongShape: SdkEvent = { deliveryClass: 'operational', emittedAtMs: 1, event: 'command-processed:{"nope":1}' };
  assert.equal(commandPayload(bad), null);
  assert.equal(commandPayload(wrongShape), null);
  assert.equal(commandPayload(TIMER), null);
});

test('isTimerExecuted and timerTag extract the timer tag', () => {
  assert.equal(isTimerExecuted(TIMER), true);
  assert.equal(timerTag(TIMER), 'boss');
  assert.equal(isTimerExecuted(COMMAND_STRING), false);
  assert.equal(timerTag(COMMAND_STRING), null);
  assert.equal(isTimerExecuted(PLAIN('event-queued')), false);
  assert.equal(timerTag(PLAIN('event-queued')), null);
});

test('toPayload builds the discriminated payload view', () => {
  assert.deepEqual(toPayload(PLAIN('session-opened')), { tag: 'session-opened' });
  assert.deepEqual(toPayload(COMMAND_STRING), { tag: 'command-processed', command: { type: 'score', payload: { points: 10 }, emittedAtMs: 5 } });
  assert.deepEqual(toPayload(TIMER), { tag: 'timer-executed', timerTag: 'boss' });
});

test('isKnownTag covers every tag the runtime can emit', () => {
  for (const tag of ['sdk-starting', 'sdk-started', 'configuration-accepted', 'sdk-stopping', 'sdk-stopped', 'session-opened', 'session-refreshed', 'session-closed', 'session-logout-failed', 'event-queued', 'command-processed', 'timer-executed']) {
    assert.equal(isKnownTag(tag), true, tag);
  }
  for (const tag of ['unknown', 'session-expired', 'purchase-verified', '']) {
    assert.equal(isKnownTag(tag), false, tag);
  }
});

test('emit visits a live set: a listener removed during dispatch is skipped', () => {
  const dispatcher = new EventDispatcher();
  const seen: string[] = [];
  const b = () => seen.push('b');
  dispatcher.on(CATCH_ALL, () => {
    seen.push('a');
    dispatcher.off(CATCH_ALL, b);
  });
  dispatcher.on(CATCH_ALL, b);
  dispatcher.emit(CATCH_ALL, PLAIN('event-queued'));
  assert.deepEqual(seen, ['a']);
});

test('emit without removal still delivers every listener', () => {
  const dispatcher = new EventDispatcher();
  const seen: string[] = [];
  dispatcher.on(CATCH_ALL, () => seen.push('a'));
  dispatcher.on(CATCH_ALL, () => seen.push('b'));
  dispatcher.emit(CATCH_ALL, PLAIN('event-queued'));
  assert.deepEqual(seen, ['a', 'b']);
});
