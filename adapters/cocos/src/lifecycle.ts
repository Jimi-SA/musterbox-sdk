// lifecycle.ts — LifecycleManager.
//
// The engine-facing relay that maps Cocos calls onto the SDK facade. It holds
// exactly two adapter-local flags (`ready`, `started`) — mirroring
// `@musterbox/sdk-js`'s `#initialized`/`#started` — and nothing else. All
// session/token/queue/transport state lives in the certified runtime. The
// method surface mirrors the sdk-js `MusterBox` class one-for-one so Cocos
// games get the identical API as every other adapter.

import { MusterBoxError } from './errors.js';
import { callAsync, callSync, discoverFacade, parseJsonString, toPayloadJson } from './bridge.js';
import type { MusterBoxFacade } from './types.js';
import type {
  Diagnostics,
  MusterBoxConfig,
  RuntimeStatus,
  SdkEvent,
  SessionInfo,
  SessionStatus,
  SubmitResult,
  TickResult,
} from './types.js';

export class LifecycleManager {
  private readonly _facade: MusterBoxFacade;
  private _ready = false;
  private _started = false;

  /** @param facade Optional facade override (defaults to `window.MusterBoxWeb`). */
  constructor(facade?: MusterBoxFacade) {
    this._facade = facade ?? discoverFacade();
  }

  /** True once `initialize()` has succeeded. */
  public get isReady(): boolean {
    return this._ready;
  }

  /** True once `start()` has succeeded. */
  public get isStarted(): boolean {
    return this._started;
  }

  /** Initialize the certified runtime with a config object (idempotent). */
  public async initialize(config: MusterBoxConfig): Promise<RuntimeStatus> {
    if (this._ready) {
      return this.getStatus();
    }
    const status = await callAsync(() => this._facade.create(JSON.stringify(config)));
    this._ready = true;
    return parseJsonString(status, null) as RuntimeStatus;
  }

  /** Start the runtime (commands accepted). */
  public start(): RuntimeStatus {
    this.requireReady();
    const status = callSync(() => this._facade.start());
    this._started = true;
    return parseJsonString(status, null) as RuntimeStatus;
  }

  /** Authenticate with identifier/password; resolves to session data. */
  public async authenticate(identifier: string, password: string): Promise<SessionInfo> {
    this.requireReady();
    const session = await callAsync(() => this._facade.authenticate(identifier, password));
    return parseJsonString(session, null) as SessionInfo;
  }

  /** Rotate credentials using the stored refresh token. */
  public async refresh(): Promise<RuntimeStatus> {
    this.requireReady();
    const status = await callAsync(() => this._facade.refresh());
    return parseJsonString(status, null) as RuntimeStatus;
  }

  /** Log out (server revocation + local cleanup). */
  public async logout(): Promise<RuntimeStatus> {
    this.requireReady();
    const status = await callAsync(() => this._facade.logout());
    return parseJsonString(status, null) as RuntimeStatus;
  }

  /** Submit a gameplay event. Payload may be an object or a JSON string. */
  public submitEvent(kind: string, payload: unknown): SubmitResult {
    this.requireReady();
    const result = callSync(() => this._facade.submitEvent(kind, toPayloadJson(payload)));
    return parseJsonString(result, null) as SubmitResult;
  }

  /** Advance the manual-mode runtime by one tick. */
  public tick(): TickResult {
    this.requireStarted();
    const result = callSync(() => this._facade.tick());
    return parseJsonString(result, null) as TickResult;
  }

  /** Poll up to `maximum` emitted SDK events. */
  public pollEvents(maximum = 10): SdkEvent[] {
    this.requireReady();
    const events = callSync(() => this._facade.pollEvents(maximum));
    const parsed = parseJsonString(events, []);
    return Array.isArray(parsed) ? (parsed as SdkEvent[]) : [];
  }

  /** Current runtime status. */
  public getStatus(): RuntimeStatus {
    this.requireReady();
    return parseJsonString(callSync(() => this._facade.getStatus()), null) as RuntimeStatus;
  }

  /**
   * Read-only projection of session state (auth + session info + runtime
   * state). A pure view of `getStatus()` for UI/game code; the runtime owns
   * the session — this adapter performs no session decision-making (ADR-090).
   */
  public getSessionStatus(): SessionStatus {
    const status = this.getStatus();
    return {
      authenticated: status.authenticated,
      session: status.session,
      state: status.state,
    };
  }

  /** Current diagnostics snapshot. */
  public getDiagnostics(): Diagnostics {
    this.requireReady();
    return parseJsonString(callSync(() => this._facade.getDiagnostics()), null) as Diagnostics;
  }

  /** Drain pending async work scheduled on the JS executor (test helper). */
  public async flush(): Promise<void> {
    this.requireReady();
    await callAsync(() => this._facade.flush());
  }

  /** Gracefully shut down the runtime and release the page-level singleton. */
  public shutdown(): void {
    try {
      if (this._ready) {
        callSync(() => this._facade.shutdown());
      }
    } finally {
      this._ready = false;
      this._started = false;
    }
  }

  private requireReady(): void {
    if (!this._ready) {
      throw new MusterBoxError(
        'NOT_INITIALIZED',
        'runtime is not initialized; await initialize() first',
      );
    }
  }

  private requireStarted(): void {
    if (!this._started) {
      throw new MusterBoxError('NOT_STARTED', 'runtime is not started; call start() first');
    }
  }
}
