// types.ts — adapter surface types.
//
// The types below mirror the canonical SDK surface exactly
// (`@musterbox/sdk-js` index.d.ts, which maps 1:1 onto
// `crates/musterbox-wasm/src/config.rs::WasmConfig` and the wasm JSON
// boundary). They are inlined rather than imported from `@musterbox/sdk-ts`
// so the adapter is fully self-contained: Cocos Creator compiles only a
// project's `assets/` directory and cannot resolve npm packages, so a project
// copies this library (via scripts/sync-demo-lib.sh) with zero external type
// dependencies. Drift is prevented by the compile-time compatibility check in
// tests/types.compat.ts, which asserts mutual assignability with the
// `@musterbox/sdk-ts` declarations.
//
// This file contains type-only definitions and no logic.

export type Environment = 'local' | 'sandbox' | 'staging' | 'production';
export type CredentialStoreKind = 'memory' | 'localStorage' | 'sessionStorage';

/** Browser runtime configuration (camelCase of WasmConfig). */
export interface MusterBoxConfig {
  /** Public game identifier (not a secret). Required, non-empty. */
  gameId: string;
  environment?: Environment;
  /** Control-plane base URL override (e.g. https://api.musterbox.com). */
  baseUrl?: string;
  /** Backend authentication API base URL (default derived from environment + /api/v1). */
  authBaseUrl?: string;
  credentialStore?: CredentialStoreKind;
  eventQueueCapacity?: number;
  maxEventSizeBytes?: number;
  requestTimeoutMs?: number;
  shutdownTimeoutMs?: number;
  /** Percentage of token lifetime before refresh is triggered (10–95). */
  refreshThresholdPercent?: number;
  clockSkewGraceMs?: number;
  /** Request a persistent (offline) refresh token. */
  oneClick?: boolean;
  deviceId?: string;
  deviceName?: string;
  deviceOs?: string;
  location?: string;
  wsUrl?: string;
  wsHeartbeatIntervalMs?: number;
  wsMaxReconnectAttempts?: number;
}

export type RuntimeState =
  | 'uninitialized'
  | 'starting'
  | 'running'
  | 'degraded'
  | 'stopping'
  | 'stopped'
  | 'failed';

export type HealthStatus = 'healthy' | 'degraded' | 'unhealthy' | 'stopping' | 'stopped';

export interface SessionInfo {
  sessionId: string;
  gameId: string;
  accessTokenExpiresAtMs: number;
  refreshTokenExpiresAtMs: number;
  issuedAtMs: number;
}

export interface RuntimeStatus {
  initialized: boolean;
  state: RuntimeState;
  started: boolean;
  healthStatus: HealthStatus;
  environment: string;
  authenticated: boolean;
  session: SessionInfo | null;
  uptimeMs: number | null;
  version: string;
  credentialStore: CredentialStoreKind | null;
}

export interface SdkEvent {
  deliveryClass: 'critical' | 'operational' | 'diagnostic';
  emittedAtMs: number;
  /** String tag (e.g. `'session-opened'`) or, for command echoes, parsed JSON. */
  event: unknown;
}

// ---------------------------------------------------------------------------
// Strongly typed event surface.
//
// These types mirror the certified runtime's documented event stream
// (`crates/musterbox-wasm/src/runtime.rs::event_to_json`). The runtime emits
// `SdkEvent.event` as either a plain string tag or, for command echoes, the
// parsed JSON envelope. The tag unions below cover every tag the runtime can
// emit today. Purchase and transport events are NOT part of the certified web
// runtime (the 13-function wasm surface, ADR-086 — purchases exist only on the
// native C ABI 1.2.0, ADR-089); they are deliberately not fabricated here.
// These are types only — the adapter performs no classification (ADR-090).

export type SdkEventTag =
  | 'sdk-starting'
  | 'sdk-started'
  | 'configuration-accepted'
  | 'sdk-stopping'
  | 'sdk-stopped'
  | 'session-opened'
  | 'session-refreshed'
  | 'session-closed'
  | 'session-logout-failed'
  | 'event-queued'
  | 'command-processed'
  | 'timer-executed';

export type LifecycleEventTag =
  | 'sdk-starting'
  | 'sdk-started'
  | 'configuration-accepted'
  | 'sdk-stopping'
  | 'sdk-stopped';

export type SessionEventTag =
  | 'session-opened'
  | 'session-refreshed'
  | 'session-closed'
  | 'session-logout-failed';

export type GameplayEventTag = 'event-queued';

/**
 * Payload of a `command-processed` event: the original submit-event envelope
 * echoed back by the pipeline (`{ type, payload, emittedAtMs }`).
 */
export interface CommandProcessedPayload {
  type: string;
  payload: unknown;
  emittedAtMs: number;
}

/** Payload of a `timer-executed:<tag>` event. */
export interface TimerExecutedPayload {
  timerTag: string;
}

/**
 * Discriminated payload for an `SdkEvent`. `SdkEventTag` events carry a plain
 * string tag; `command-processed` carries the parsed envelope;
 * `timer-executed` carries the timer tag.
 */
export type SdkEventPayload =
  | { tag: SdkEventTag }
  | { tag: 'command-processed'; command: CommandProcessedPayload }
  | { tag: 'timer-executed'; timerTag: string };

export interface TickResult {
  commands_processed: number;
  events_emitted: number;
  timers_executed: number;
  remaining_command_depth: number;
  remaining_event_depth: number;
  has_more_work: boolean;
  state_changed: boolean;
  errors: unknown[];
}

export interface Diagnostics {
  sdk_version: string;
  protocol_version: string;
  runtime_mode: string;
  lifecycle_state: string;
  health_status: string;
  command_queue_capacity: number;
  command_queue_depth: number;
  event_queue_capacity: number;
  event_queue_depth: number;
  worker_count: number;
  workers_running: number;
  workers_failed: number;
  restart_count: number;
  panic_count: number;
  last_failure_code?: string;
  started_at_ms?: number;
  uptime_ms?: number;
  cancellation_requested: boolean;
  platform: { runtime: 'browser'; credentialStore: string };
}

export interface SubmitResult {
  accepted: boolean;
}

/**
 * Read-only projection of the session portion of `RuntimeStatus` (the runtime
 * owns session state; this is a pure view for UI/game code).
 */
export interface SessionStatus {
  authenticated: boolean;
  session: SessionInfo | null;
  state: RuntimeState;
}

export interface MusterBoxErrorShape {
  code: string;
  message: string;
}

/**
 * The `window.MusterBoxWeb` facade installed by the build template
 * (build-templates/web-desktop/index.html). It wraps `@musterbox/sdk-js` and
 * mirrors its class surface exactly: async methods return Promises, everything
 * else is synchronous, and the JSON-string boundary is handled inside the
 * facade. This interface is the Layer-2 seam the adapter relays through.
 */
export interface MusterBoxFacade {
  create(configJson: string): Promise<unknown>;
  start(): unknown;
  submitEvent(kind: string, payloadJson: string): unknown;
  tick(): unknown;
  pollEvents(maximum: number): unknown;
  getStatus(): unknown;
  getDiagnostics(): unknown;
  authenticate(identifier: string, password: string): Promise<unknown>;
  refresh(): Promise<unknown>;
  logout(): Promise<unknown>;
  flush(): Promise<unknown>;
  shutdown(): void;
}
