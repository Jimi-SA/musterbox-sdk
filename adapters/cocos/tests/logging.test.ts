import { test } from 'node:test';
import assert from 'node:assert/strict';

import { logInfo, logWarn, logError } from '../src/logging.js';

test('logging falls back to console when cc is unavailable', () => {
  const originalLog = console.log;
  const originalWarn = console.warn;
  const originalError = console.error;
  const calls: Array<[string, unknown]> = [];
  console.log = ((message: unknown, ...rest: unknown[]) => calls.push(['log', [message, ...rest]])) as typeof console.log;
  console.warn = ((message: unknown, ...rest: unknown[]) => calls.push(['warn', [message, ...rest]])) as typeof console.warn;
  console.error = ((message: unknown, ...rest: unknown[]) => calls.push(['error', [message, ...rest]])) as typeof console.error;

  try {
    delete (globalThis as Record<string, unknown>).cc;
    logInfo('hello', 1);
    logWarn('careful', 2);
    logError('bad', 3);
    assert.equal(calls.length, 3);
    assert.equal(calls[0][0], 'log');
    assert.equal(calls[1][0], 'warn');
    assert.equal(calls[2][0], 'error');
  } finally {
    console.log = originalLog;
    console.warn = originalWarn;
    console.error = originalError;
  }
});

test('logging routes to cc.log/cc.warn/cc.error when cc is present', () => {
  const calls: string[] = [];
  (globalThis as Record<string, unknown>).cc = {
    log: (..._args: unknown[]) => calls.push('log'),
    warn: (..._args: unknown[]) => calls.push('warn'),
    error: (..._args: unknown[]) => calls.push('error'),
  };

  try {
    logInfo('a');
    logWarn('b');
    logError('c');
    assert.deepEqual(calls, ['log', 'warn', 'error']);
  } finally {
    delete (globalThis as Record<string, unknown>).cc;
  }
});

test('logging falls back per-function when cc is partial', () => {
  const calls: string[] = [];
  (globalThis as Record<string, unknown>).cc = {
    error: (..._args: unknown[]) => calls.push('cc.error'),
  };
  const originalLog = console.log;
  console.log = (() => calls.push('console.log')) as typeof console.log;

  try {
    logInfo('a');
    logError('c');
    assert.deepEqual(calls, ['console.log', 'cc.error']);
  } finally {
    console.log = originalLog;
    delete (globalThis as Record<string, unknown>).cc;
  }
});
