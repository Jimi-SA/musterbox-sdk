// helpers.ts — shared test helpers for the adapter suite.
//
// A fake `MusterBoxFacade` implementing the same contract the build template
// installs on `window.MusterBoxWeb`. Async methods return Promises, everything
// else is synchronous, and the JSON-string boundary is honored exactly as the
// real facade does — so the adapter is tested against a faithful contract.

import type { MusterBoxFacade } from '../src/types.js';

export const STATUS_RUNNING = JSON.stringify({
  initialized: true,
  state: 'running',
  started: true,
  healthStatus: 'healthy',
  environment: 'sandbox',
  authenticated: false,
  session: null,
  uptimeMs: 1,
  version: '1.0.0',
  credentialStore: 'memory',
});

export function mockFacade(overrides?: Partial<MusterBoxFacade>): MusterBoxFacade {
  const facade: MusterBoxFacade = {
    create: async (configJson) =>
      JSON.stringify({
        initialized: true,
        state: 'uninitialized',
        started: false,
        healthStatus: 'healthy',
        environment: JSON.parse(configJson).environment ?? 'sandbox',
        authenticated: false,
        session: null,
        uptimeMs: null,
        version: '1.0.0',
        credentialStore: 'memory',
      }),
    start: () => STATUS_RUNNING,
    submitEvent: () => JSON.stringify({ accepted: true }),
    tick: () =>
      JSON.stringify({
        commands_processed: 0,
        events_emitted: 0,
        timers_executed: 0,
        remaining_command_depth: 0,
        remaining_event_depth: 0,
        has_more_work: false,
        state_changed: false,
        errors: [],
      }),
    pollEvents: () => '[]',
    getStatus: () => STATUS_RUNNING,
    getDiagnostics: () =>
      JSON.stringify({ sdk_version: '1.0.0', protocol_version: '1', lifecycle_state: 'running' }),
    authenticate: async () =>
      JSON.stringify({
        sessionId: 'sess-1',
        gameId: 'game-1',
        accessTokenExpiresAtMs: 1,
        refreshTokenExpiresAtMs: 2,
        issuedAtMs: 3,
      }),
    refresh: async () => STATUS_RUNNING,
    logout: async () =>
      JSON.stringify({
        ...JSON.parse(STATUS_RUNNING),
        authenticated: false,
        state: 'stopped',
      }),
    flush: async () => undefined,
    shutdown: () => undefined,
  };
  return { ...facade, ...overrides };
}

/** Install `facade` under a unique global name; returns the name + cleanup. */
export function installFacade(facade: MusterBoxFacade): { name: string; cleanup: () => void } {
  const name = `__mb_test_${Math.random().toString(36).slice(2)}`;
  (globalThis as unknown as Record<string, unknown>)[name] = facade;
  return {
    name,
    cleanup: () => {
      delete (globalThis as unknown as Record<string, unknown>)[name];
    },
  };
}
