// MusterBox.ts — Cocos Creator Component host for the adapter.
//
// A thin `Component` that hosts the LifecycleManager + EventDispatcher and
// wires them into the Cocos engine lifecycle: the runtime event outbox is
// drained once per frame from `update(dt)`, and `onDestroy()` guarantees the
// page-level SDK singleton is released on teardown. Games attach this component
// to a persistent node (or self-attach at runtime for headless builds) and call
// the same API surface as `@musterbox/sdk-js`.
//
// All business logic lives in the certified runtime; this file is wiring only.

import { _decorator, Component } from 'cc';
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

import { EventDispatcher, type SdkEventListener } from './events.js';
import { LifecycleManager } from './lifecycle.js';
import { forwardConfig } from './config.js';
import { isFacadeAvailable } from './bridge.js';
import { MusterBoxError } from './errors.js';
import { logWarn } from './logging.js';
import { SDK_VERSION } from './version.js';

const { ccclass } = _decorator;

/**
 * Cocos Creator component that exposes the certified MusterBox SDK to game
 * code. One live runtime is permitted per page (enforced by the SDK); attach a
 * single instance to a persistent node.
 */
@ccclass('MusterBox')
export class MusterBox extends Component {
  private readonly _events = new EventDispatcher();
  private _manager: LifecycleManager | null = null;
  private _poll: ((maximum: number) => SdkEvent[]) | null = null;

  private get manager(): LifecycleManager {
    if (!this._manager) {
      this._manager = new LifecycleManager();
    }
    return this._manager;
  }

  /** True when the MusterBox build template facade is present on the page. */
  public get isAvailable(): boolean {
    return isFacadeAvailable();
  }

  /** True once `initialize()` has succeeded. */
  public get isReady(): boolean {
    return this._manager?.isReady ?? false;
  }

  /** True once `start()` has succeeded. */
  public get isStarted(): boolean {
    return this._manager?.isStarted ?? false;
  }

  /** Adapter SDK version (the `@musterbox/cocos` release). */
  public get version(): string {
    return SDK_VERSION;
  }

  /** Subscribe to SDK events (`deliveryClass` or `'*'`). Returns unsubscribe. */
  public on(kind: string, listener: SdkEventListener): () => void {
    return this._events.on(kind, listener);
  }

  /** Remove an event listener. */
  public off(kind: string, listener: SdkEventListener): void {
    this._events.off(kind, listener);
  }

  /** Initialize the certified runtime (idempotent while alive). */
  public async initialize(config: MusterBoxConfig): Promise<RuntimeStatus> {
    return this.manager.initialize(forwardConfig(config));
  }

  /** Start the runtime (commands accepted). */
  public start(): RuntimeStatus {
    return this.manager.start();
  }

  /** Authenticate with identifier/password; resolves to session data. */
  public async authenticate(identifier: string, password: string): Promise<SessionInfo> {
    return this.manager.authenticate(identifier, password);
  }

  /** Rotate credentials using the stored refresh token. */
  public async refresh(): Promise<RuntimeStatus> {
    return this.manager.refresh();
  }

  /** Log out (server revocation + local cleanup). */
  public async logout(): Promise<RuntimeStatus> {
    return this.manager.logout();
  }

  /** Submit a gameplay event. Payload may be an object or a JSON string. */
  public submitEvent(kind: string, payload: unknown): SubmitResult {
    return this.manager.submitEvent(kind, payload);
  }

  /** Advance the manual-mode runtime by one tick. */
  public tick(): TickResult {
    return this.manager.tick();
  }

  /** Poll up to `maximum` emitted SDK events (also drained per frame). */
  public pollEvents(maximum = 10): SdkEvent[] {
    return this._manager ? this._manager.pollEvents(maximum) : [];
  }

  /** Current runtime status. */
  public getStatus(): RuntimeStatus {
    if (!this._manager) {
      throw new MusterBoxError(
        'NOT_INITIALIZED',
        'runtime is not initialized; await initialize() first',
      );
    }
    return this._manager.getStatus();
  }

  /** Read-only projection of session state (auth + session info + runtime state). */
  public getSessionStatus(): SessionStatus {
    return this.manager.getSessionStatus();
  }

  /** Current diagnostics snapshot. */
  public getDiagnostics(): Diagnostics {
    if (!this._manager) {
      throw new MusterBoxError(
        'NOT_INITIALIZED',
        'runtime is not initialized; await initialize() first',
      );
    }
    return this._manager.getDiagnostics();
  }

  /** Drain pending async work scheduled on the JS executor (test helper). */
  public async flush(): Promise<void> {
    if (this._manager) {
      await this._manager.flush();
    }
  }

  /** Gracefully shut down the runtime and release the page-level singleton. */
  public shutdown(): void {
    const manager = this._manager;
    this._manager = null;
    if (manager) {
      manager.shutdown();
      this._events.clear();
    }
  }

  /** Drain the runtime event outbox once per frame. */
  protected update(_deltaTime: number): void {
    const manager = this._manager;
    if (manager?.isReady) {
      if (!this._poll) {
        this._poll = manager.pollEvents.bind(manager);
      }
      this._events.drain(this._poll);
    }
  }

  /** Release the page-level SDK singleton on component teardown. */
  protected onDestroy(): void {
    if (this._manager) {
      logWarn('[MusterBox] component destroyed with an active runtime; releasing the SDK');
      this.shutdown();
    }
  }
}
