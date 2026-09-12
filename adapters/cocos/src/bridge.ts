// bridge.ts — Layer 2 SDK bridge.
//
// Discovers the `window.MusterBoxWeb` facade installed by the build template
// and relays calls across it. This is pure marshaling: JSON boundary
// helpers, error-shape conversion, and facade discovery. It performs no
// business logic (ADR-081 Layer 3, ADR-090) — it is the TypeScript analogue of
// Unity's `NativeBindings` / Unreal's `FMusterBoxNative`.

import { MusterBoxError, isMusterBoxErrorShape } from './errors.js';
import type { MusterBoxFacade } from './types.js';

/** Facade installed by the MusterBox build template. */
export const DEFAULT_FACADE_NAME = 'MusterBoxWeb';

let facadeName = DEFAULT_FACADE_NAME;

/** Override the facade name (test injection). */
export function setFacadeName(name: string): void {
  facadeName = name;
}

/** The currently configured facade name. */
export function getFacadeName(): string {
  return facadeName;
}

function globalObject(): Record<string, unknown> {
  return (typeof globalThis !== 'undefined' ? globalThis : {}) as Record<string, unknown>;
}

/** True when the MusterBox facade is present on the page. */
export function isFacadeAvailable(): boolean {
  return typeof globalObject()[facadeName] !== 'undefined';
}

/**
 * Resolve the facade, throwing a typed `MusterBoxError` when the build
 * template is missing so Cocos games get an actionable message.
 */
export function discoverFacade(): MusterBoxFacade {
  const value = globalObject()[facadeName];
  if (value === null || typeof value !== 'object') {
    throw new MusterBoxError(
      'NOT_AVAILABLE',
      `${facadeName} is missing — use the MusterBox build-template (build-templates/web-desktop/index.html)`,
    );
  }
  return value as MusterBoxFacade;
}

/** Parse a JSON-string boundary value, mirroring `@musterbox/sdk-js`. */
export function parseJsonString(value: unknown, fallback: unknown): unknown {
  if (typeof value !== 'string') {
    return value === undefined ? fallback : value;
  }
  try {
    return JSON.parse(value);
  } catch {
    return fallback === undefined ? value : fallback;
  }
}

/** Convert a thrown value into a `MusterBoxError`, mirroring sdk-js. */
export function raise(thrown: unknown): never {
  const parsed = parseJsonString(thrown, null);
  if (isMusterBoxErrorShape(parsed)) {
    throw new MusterBoxError(parsed.code, parsed.message);
  }
  const message = typeof thrown === 'string' ? thrown : String(thrown ?? 'unknown error');
  throw new MusterBoxError('INTERNAL', message);
}

/** Run a synchronous facade call, converting any throw into `MusterBoxError`. */
export function callSync<T>(fn: () => T): T {
  try {
    return fn();
  } catch (error) {
    raise(error);
  }
}

/** Run an asynchronous facade call, converting any rejection into `MusterBoxError`. */
export async function callAsync<T>(fn: () => Promise<T>): Promise<T> {
  try {
    return await fn();
  } catch (error) {
    raise(error);
  }
}

/** Serialize an event payload to the JSON-string boundary (object or string). */
export function toPayloadJson(payload: unknown): string {
  return typeof payload === 'string' ? payload : JSON.stringify(payload ?? null);
}
