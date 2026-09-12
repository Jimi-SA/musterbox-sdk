// MusterBox SDK — JavaScript runtime wrapper.
//
// Thin, behaviour-free facade over the certified WebAssembly runtime
// (@musterbox/sdk-wasm). All business logic lives in the Rust runtime; this
// module only:
//   1. maps the snake_case wasm exports onto a camelCase class API,
//   2. serializes/parses the JSON-string boundary,
//   3. converts thrown `{code, message}` strings into typed MusterBoxError.
//
// The runtime is a single module-level singleton per page (the Rust runtime is
// held in a thread_local slot); MusterBox therefore permits exactly one
// live instance at a time and resets on shutdown().

import initWasm, {
  init as initRuntime,
  version as runtimeVersion,
  start as startRuntime,
  authenticate as authenticateRuntime,
  get_access_token as getAccessTokenRuntime,
  refresh as refreshRuntime,
  logout as logoutRuntime,
  submit_event as submitEventRuntime,
  tick as tickRuntime,
  poll_events as pollEventsRuntime,
  get_status as getStatusRuntime,
  get_diagnostics as getDiagnosticsRuntime,
  shutdown as shutdownRuntime,
  flush as flushRuntime,
} from '@musterbox/sdk-wasm';

export const SDK_NAME = 'musterbox-sdk-js';
export const SDK_VERSION = '1.0.0';

const defaultBindings = {
  initWasm,
  runtimeVersion,
  initRuntime,
  startRuntime,
  authenticateRuntime,
  getAccessTokenRuntime,
  refreshRuntime,
  logoutRuntime,
  submitEventRuntime,
  tickRuntime,
  pollEventsRuntime,
  getStatusRuntime,
  getDiagnosticsRuntime,
  shutdownRuntime,
  flushRuntime,
};

export function isMusterBoxErrorShape(value) {
  return (
    value !== null &&
    typeof value === 'object' &&
    typeof value.code === 'string' &&
    typeof value.message === 'string'
  );
}

/** Error raised by the SDK; `code` is a stable machine-readable error code. */
export class MusterBoxError extends Error {
  constructor(code, message) {
    super(message);
    this.name = 'MusterBoxError';
    this.code = code;
  }
}

function parseJsonString(value, fallback) {
  if (typeof value !== 'string') {
    return value === undefined ? fallback : value;
  }
  try {
    return JSON.parse(value);
  } catch {
    return fallback === undefined ? value : fallback;
  }
}

/** Convert a value thrown across the wasm boundary into a MusterBoxError. */
function raise(thrown) {
  const parsed = parseJsonString(thrown, null);
  if (isMusterBoxErrorShape(parsed)) {
    throw new MusterBoxError(parsed.code, parsed.message);
  }
  const message = typeof thrown === 'string' ? thrown : String(thrown ?? 'unknown error');
  throw new MusterBoxError('INTERNAL', message);
}

/**
 * Browser runtime facade.
 *
 * ```js
 * const box = new MusterBox({ gameId: 'game-1', environment: 'sandbox' });
 * await box.init();
 * box.start();
 * const events = box.pollEvents(10);
 * ```
 */
export class MusterBox {
  static #live;

  #bindings;
  #config;
  #gameKey;
  #fetch;
  #initialized = false;
  #started = false;

  constructor(config, bindings = defaultBindings, deps = {}) {
    if (MusterBox.#live) {
      throw new MusterBoxError(
        'ALREADY_INITIALIZED',
        'a MusterBox runtime is already active on this page; call shutdown() first',
      );
    }
    if (config === null || typeof config !== 'object') {
      throw new MusterBoxError('INVALID_CONFIG', 'config must be an object');
    }
    // `gameKey` is a browser-safe Game SDK credential (public by design, like
    // a public API key). It is never handed to the Rust runtime — it only
    // authenticates the generic Game SDK REST endpoints below.
    const { gameKey, ...runtimeConfig } = config;
    this.#gameKey = gameKey;
    this.#config = runtimeConfig;
    this.#bindings = bindings;
    this.#fetch = typeof deps.fetch === 'function' ? deps.fetch : globalThis.fetch;
    MusterBox.#live = this;
  }

  /** SDK package version (semver of the JS wrapper, not the runtime). */
  get version() {
    return SDK_VERSION;
  }

  /** The compiled Rust runtime version string (after the module is loaded). */
  get runtimeVersion() {
    return this.#call(() => this.#bindings.runtimeVersion());
  }

  #requireLoaded() {
    if (!this.#initialized) {
      throw new MusterBoxError(
        'NOT_INITIALIZED',
        'runtime is not initialized; await init() first',
      );
    }
  }

  #requireStarted() {
    if (!this.#started) {
      throw new MusterBoxError('NOT_STARTED', 'runtime is not started; call start() first');
    }
  }

  #call(fn) {
    try {
      return fn();
    } catch (error) {
      raise(error);
    }
  }

  async #callAsync(fn) {
    try {
      return await fn();
    } catch (error) {
      raise(error);
    }
  }

  /** Load the WASM module and initialize the runtime with the config. */
  async init() {
    if (this.#initialized) {
      return this.getStatus();
    }
    await this.#bindings.initWasm();
    try {
      const status = this.#call(() =>
        this.#bindings.initRuntime(JSON.stringify(this.#config)),
      );
      this.#initialized = true;
      return parseJsonString(status, null);
    } catch (error) {
      // A rejected init must not leave the page-level singleton claimed,
      // otherwise the caller can never construct another runtime.
      MusterBox.#live = null;
      throw error;
    }
  }

  /** Start the runtime (commands accepted). Returns the current status. */
  start() {
    this.#requireLoaded();
    const status = this.#call(() => this.#bindings.startRuntime());
    this.#started = true;
    return parseJsonString(status, null);
  }

  /** Authenticate with identifier/password; resolves to session JSON. */
  async authenticate(identifier, password) {
    this.#requireLoaded();
    if (typeof identifier !== 'string' || typeof password !== 'string') {
      throw new MusterBoxError(
        'INVALID_ARGUMENT',
        'authenticate(identifier, password) expects two strings',
      );
    }
    const session = await this.#callAsync(() =>
      this.#bindings.authenticateRuntime(identifier, password),
    );
    return parseJsonString(session, null);
  }

  /** Rotate credentials using the stored refresh token. */
  async refresh() {
    this.#requireLoaded();
    const status = await this.#callAsync(() => this.#bindings.refreshRuntime());
    return parseJsonString(status, null);
  }

  /**
   * Return the authenticated session's short-lived access token.
   *
   * Only available after a successful `authenticate()`/`refresh()`. The token
   * is the bearer identity of this page's own MusterBox session, released so
   * the host application can call authenticated platform endpoints (such as
   * the Game SDK Match surfaces). Treat it like a session secret: never log
   * it, and never embed it in a public bundle.
   */
  getAccessToken() {
    this.#requireLoaded();
    return this.#call(() => this.#bindings.getAccessTokenRuntime());
  }

  /**
   * Generic Game SDK integration: open a platform Game session.
   *
   * Talks to the documented `POST /game-sdk/:gameId/sessions` platform API
   * using this page's authenticated session (see `getAccessToken`). The
   * response includes generic Match context (tournament, participant, slot)
   * which any game uses to validate/identify its Match participants.
   *
   * Requires `gameKey` in the config (the browser-safe Game SDK credential).
   */
  async openSession(options) {
    this.#requireLoaded();
    if (!this.#gameKey) {
      throw new MusterBoxError(
        'INVALID_CONFIG',
        'openSession() requires the gameKey to be configured',
      );
    }
    if (!options || typeof options.matchId !== 'number' || typeof options.environment !== 'string') {
      throw new MusterBoxError(
        'INVALID_ARGUMENT',
        'openSession({ environment, matchId }) requires a string environment and numeric matchId',
      );
    }
    return this.#requestJson('POST', `/game-sdk/${this.#config.gameId}/sessions`, {
      headers: { 'x-game-key': this.#gameKey },
      body: { environment: options.environment, matchId: options.matchId },
    });
  }

  /**
   * Generic Game SDK integration: submit a participant-validated result claim.
   *
   * Talks to the documented `POST /game-sdk/:gameId/results` platform API.
   * The `sessionToken` is the one-time launch token returned by `openSession`.
   * Outcome vocabulary is generic and game-agnostic: `PLAYER_A_WIN`,
   * `PLAYER_B_WIN`, `DRAW`. The platform reconciles the two participants'
   * claims before advancing the Tournament.
   */
  async submitResult(options) {
    this.#requireLoaded();
    if (!this.#gameKey) {
      throw new MusterBoxError(
        'INVALID_CONFIG',
        'submitResult() requires the gameKey to be configured',
      );
    }
    const outcome = options?.outcome;
    if (
      !options ||
      typeof options.matchId !== 'number' ||
      typeof options.environment !== 'string' ||
      typeof options.sessionToken !== 'string' ||
      !['PLAYER_A_WIN', 'PLAYER_B_WIN', 'DRAW'].includes(outcome)
    ) {
      throw new MusterBoxError(
        'INVALID_ARGUMENT',
        'submitResult() requires { environment, matchId, sessionToken, outcome } with outcome in PLAYER_A_WIN | PLAYER_B_WIN | DRAW',
      );
    }
    return this.#requestJson('POST', `/game-sdk/${this.#config.gameId}/results`, {
      headers: { 'x-game-key': this.#gameKey, 'x-session-token': options.sessionToken },
      body: {
        environment: options.environment,
        matchId: options.matchId,
        outcome,
        ...(options.boardHash ? { boardHash: options.boardHash } : {}),
      },
    });
  }

  /**
   * Generic authenticated HTTP against the platform API (used by the Game SDK
   * integration methods above). Maps transport + HTTP errors onto typed
   * MusterBoxError with the SDK's stable error contract.
   */
  async #requestJson(method, path, { headers = {}, body } = {}) {
    const base = this.#config.baseUrl ?? this.#config.authBaseUrl;
    if (!base) {
      throw new MusterBoxError(
        'INVALID_CONFIG',
        'a baseUrl (or authBaseUrl) is required to call platform API endpoints',
      );
    }
    const token = this.getAccessToken();
    let response;
    try {
      response = await this.#fetch(`${base}${path}`, {
        method,
        headers: {
          'content-type': 'application/json',
          authorization: `Bearer ${token}`,
          ...headers,
        },
        body: body === undefined ? undefined : JSON.stringify(body),
      });
    } catch (error) {
      throw new MusterBoxError(
        'NETWORK_ERROR',
        `request to ${method} ${path} failed: ${error && error.message ? error.message : 'unknown network error'}`,
      );
    }
    const text = await response.text();
    const parsed = text ? parseJsonString(text, null) : null;
    if (!response.ok) {
      if (isMusterBoxErrorShape(parsed)) {
        throw new MusterBoxError(parsed.code, parsed.message);
      }
      throw new MusterBoxError(
        'API_ERROR',
        `HTTP ${response.status} from ${method} ${path}${text ? `: ${text.slice(0, 200)}` : ''}`,
      );
    }
    return parsed;
  }

  /** Log out (server revocation + local cleanup). */
  async logout() {
    this.#requireLoaded();
    const status = await this.#callAsync(() => this.#bindings.logoutRuntime());
    return parseJsonString(status, null);
  }

  /**
   * Submit a gameplay event. `payload` may be an object/array (serialized to
   * JSON) or a pre-serialized JSON string. Returns `{ accepted: true }`.
   */
  submitEvent(kind, payload) {
    this.#requireLoaded();
    if (typeof kind !== 'string' || kind.trim() === '') {
      throw new MusterBoxError('INVALID_ARGUMENT', 'event kind must be a non-empty string');
    }
    const payloadJson = typeof payload === 'string' ? payload : JSON.stringify(payload ?? null);
    const result = this.#call(() => this.#bindings.submitEventRuntime(kind, payloadJson));
    return parseJsonString(result, null);
  }

  /** Advance the manual-mode runtime by one tick; returns the tick result. */
  tick() {
    this.#requireStarted();
    const result = this.#call(() => this.#bindings.tickRuntime());
    return parseJsonString(result, null);
  }

  /** Poll up to `maximum` emitted SDK events. */
  pollEvents(maximum = 10) {
    this.#requireLoaded();
    const events = this.#call(() => this.#bindings.pollEventsRuntime(maximum));
    const parsed = parseJsonString(events, []);
    return Array.isArray(parsed) ? parsed : [];
  }

  /** Current runtime status. */
  getStatus() {
    this.#requireLoaded();
    return parseJsonString(this.#call(() => this.#bindings.getStatusRuntime()), null);
  }

  /** Current diagnostics snapshot. */
  getDiagnostics() {
    this.#requireLoaded();
    return parseJsonString(this.#call(() => this.#bindings.getDiagnosticsRuntime()), null);
  }

  /** Drain pending async work scheduled on the JS executor (test helper). */
  async flush() {
    this.#requireLoaded();
    await this.#callAsync(() => this.#bindings.flushRuntime());
  }

  /** Gracefully shut down the runtime and release the page-level singleton. */
  shutdown() {
    this.#call(() => this.#bindings.shutdownRuntime());
    this.#started = false;
    this.#initialized = false;
    MusterBox.#live = null;
  }
}

/**
 * One-shot convenience: create, load and initialize a runtime in a single call.
 *
 * ```js
 * const box = await createMusterBox({ gameId: 'game-1' });
 * box.start();
 * ```
 */
export async function createMusterBox(config, bindings = defaultBindings, deps = {}) {
  const box = new MusterBox(config, bindings, deps);
  await box.init();
  return box;
}

export { defaultBindings };
