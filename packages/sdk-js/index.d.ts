// Type declarations for @musterbox/sdk-js.
//
// The implementation is plain JavaScript (src/index.js); this file is the
// canonical TypeScript surface. Shape names mirror the wasm JSON boundary
// exactly (see crates/musterbox-wasm/src/api.rs).

export declare const SDK_NAME: 'musterbox-sdk-js';
export declare const SDK_VERSION: '1.0.0';

export type Environment = 'local' | 'sandbox' | 'staging' | 'production';
export type CredentialStoreKind = 'memory' | 'localStorage' | 'sessionStorage';

/** Browser runtime configuration (camelCase of crates/musterbox-wasm/src/config.rs::WasmConfig). */
export interface MusterBoxConfig {
  /** Public game identifier (not a secret). Required, non-empty. */
  gameId: string;
  /**
   * Browser-safe Game SDK credential (`x-game-key`). Public by design like a
   * public API key; used by openSession()/submitResult() against the generic
   * Game SDK REST endpoints. Never passed to the Rust runtime.
   */
  gameKey?: string;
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
  event: unknown;
}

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

export interface MusterBoxErrorShape {
  code: string;
  message: string;
}

/** Error raised by the SDK; `code` is a stable machine-readable error code. */
export declare class MusterBoxError extends Error {
  readonly code: string;
  constructor(code: string, message: string);
}

/** Internal binding layer (injected for tests; normally from @musterbox/sdk-wasm). */
export interface MusterBoxBindings {
  initWasm(): Promise<unknown>;
  runtimeVersion(): string;
  initRuntime(configJson: string): unknown;
  startRuntime(): unknown;
  authenticateRuntime(identifier: string, password: string): Promise<unknown>;
  getAccessTokenRuntime(): unknown;
  refreshRuntime(): Promise<unknown>;
  logoutRuntime(): Promise<unknown>;
  submitEventRuntime(kind: string, payloadJson: string): unknown;
  tickRuntime(): unknown;
  pollEventsRuntime(maximum: number): unknown;
  getStatusRuntime(): unknown;
  getDiagnosticsRuntime(): unknown;
  shutdownRuntime(): unknown;
  flushRuntime(): Promise<void>;
}

/** Generic Match context the platform exposes to an integrated game. */
export interface GameSdkMatchContext {
  tournamentId: string;
  matchId: number;
  participantId: number | null;
  slot: 1 | 2 | null;
}

/** Result of opening a platform Game session (generic, game-agnostic). */
export interface GameSdkSessionInfo {
  sessionId: string;
  token: string;
  expiresAt: string;
  context: GameSdkMatchContext;
}

/** Generic, game-agnostic outcome vocabulary. */
export type GameSdkOutcome = 'PLAYER_A_WIN' | 'PLAYER_B_WIN' | 'DRAW';

export interface GameSdkResultDecision {
  decision: 'pending' | 'replay' | 'game_advance' | 'game_advance_pending_finalization' | 'dispute';
  matchId: number;
  tournamentId: string | null;
  winnerOpponent?: 1 | 2;
  reason: string;
  claimCount: number;
}

/** Dependency seam used by openSession()/submitResult() (test override). */
export interface MusterBoxDeps {
  fetch?: typeof fetch;
}

export declare const defaultBindings: MusterBoxBindings;

/**
 * Browser runtime facade. Exactly one live instance is permitted per page;
 * `shutdown()` releases the singleton.
 */
export declare class MusterBox {
  constructor(config: MusterBoxConfig, bindings?: MusterBoxBindings, deps?: MusterBoxDeps);

  /** SDK package version (semver of the JS wrapper, not the runtime). */
  readonly version: string;
  /** Compiled Rust runtime version string (after the module is loaded). */
  readonly runtimeVersion: string;

  init(): Promise<RuntimeStatus>;
  start(): RuntimeStatus;
  authenticate(identifier: string, password: string): Promise<SessionInfo>;
  /** Short-lived access token of the authenticated session (see jsdoc in src/index.js). */
  getAccessToken(): string;
  refresh(): Promise<RuntimeStatus>;
  logout(): Promise<RuntimeStatus>;
  /** Generic platform Game-session open (requires authenticated session + gameKey). */
  openSession(options: { environment: string; matchId: number }): Promise<GameSdkSessionInfo>;
  /** Generic participant-validated result claim (requires gameKey + a one-time session token). */
  submitResult(options: {
    environment: string;
    matchId: number;
    sessionToken: string;
    outcome: GameSdkOutcome;
    boardHash?: string;
  }): Promise<GameSdkResultDecision>;
  submitEvent(kind: string, payload: unknown): SubmitResult;
  tick(): TickResult;
  pollEvents(maximum?: number): SdkEvent[];
  getStatus(): RuntimeStatus;
  getDiagnostics(): Diagnostics;
  flush(): Promise<void>;
  shutdown(): void;
}

export declare function createMusterBox(
  config: MusterBoxConfig,
  bindings?: MusterBoxBindings,
  deps?: MusterBoxDeps,
): Promise<MusterBox>;

export declare function isMusterBoxErrorShape(value: unknown): value is MusterBoxErrorShape;
