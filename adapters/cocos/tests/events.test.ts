import { test } from 'node:test';
import assert from 'node:assert/strict';

import { CATCH_ALL, EventDispatcher } from '../src/events.js';
import type { SdkEvent } from '../src/types.js';

const EVENTS: SdkEvent[] = [
  { deliveryClass: 'critical', emittedAtMs: 1, event: { Lifecycle: { message: 'sdk-starting' } } },
  { deliveryClass: 'operational', emittedAtMs: 2, event: { Session: { message: 'session-authenticated' } } },
  { deliveryClass: 'diagnostic', emittedAtMs: 3, event: { Pipeline: { message: 'something' } } },
];

test('on/off subscribe and unsubscribe by kind', () => {
  const dispatcher = new EventDispatcher();
  const seen: string[] = [];
  const listener = (event: SdkEvent) => seen.push(event.deliveryClass);
  const unsubscribe = dispatcher.on('operational', listener);
  dispatcher.drain(() => EVENTS);
  assert.deepEqual(seen, ['operational']);
  unsubscribe();
  dispatcher.drain(() => EVENTS);
  assert.deepEqual(seen, ['operational']);
});

test('drain forwards each event to its deliveryClass bucket and the catch-all', () => {
  const dispatcher = new EventDispatcher();
  const buckets: Record<string, string[]> = {};
  for (const event of EVENTS) {
    buckets[event.deliveryClass] = [];
  }
  const catches: number[] = [];
  for (const event of EVENTS) {
    dispatcher.on(event.deliveryClass, (e) => buckets[e.deliveryClass].push(e.deliveryClass));
  }
  dispatcher.on(CATCH_ALL, (e) => catches.push(e.emittedAtMs));
  const count = dispatcher.drain(() => EVENTS);
  assert.equal(count, 3);
  assert.deepEqual(buckets.critical, ['critical']);
  assert.deepEqual(buckets.operational, ['operational']);
  assert.deepEqual(buckets.diagnostic, ['diagnostic']);
  assert.deepEqual(catches, [1, 2, 3]);
});

test('off removes only the matching listener', () => {
  const dispatcher = new EventDispatcher();
  const seen: string[] = [];
  const a = () => seen.push('a');
  const b = () => seen.push('b');
  dispatcher.on('*', a);
  dispatcher.on('*', b);
  dispatcher.off('*', a);
  dispatcher.emit('*', EVENTS[0]);
  assert.deepEqual(seen, ['b']);
});

test('clear removes all listeners', () => {
  const dispatcher = new EventDispatcher();
  let count = 0;
  dispatcher.on('*', () => {
    count += 1;
  });
  dispatcher.clear();
  dispatcher.drain(() => EVENTS);
  assert.equal(count, 0);
});

test('drain stops at the polled maximum', () => {
  const dispatcher = new EventDispatcher();
  let count = 0;
  dispatcher.on('*', () => {
    count += 1;
  });
  const poll = (maximum: number) => {
    assert.equal(maximum, 2);
    return EVENTS.slice(0, 2);
  };
  assert.equal(dispatcher.drain(poll, 2), 2);
  assert.equal(count, 2);
});

test('events are forwarded losslessly (never inspected or rewritten)', () => {
  const dispatcher = new EventDispatcher();
  let received: SdkEvent | null = null;
  dispatcher.on('*', (event) => {
    received = event;
  });
  dispatcher.emit('*', EVENTS[0]);
  assert.deepEqual(received, EVENTS[0]);
  const forwarded = received as SdkEvent;
  assert.equal((forwarded.event as { Lifecycle?: { message: string } }).Lifecycle?.message, 'sdk-starting');
});
