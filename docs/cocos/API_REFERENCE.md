# MusterBox Cocos — API Reference

The adapter exposes the same class surface as `@musterbox/sdk-js`, relayed to
the certified runtime. All methods are thin marshaling: **no business logic
lives in the adapter** (ADR-081 Layer 3, ADR-090).

Everything is re-exported from `@musterbox/cocos`'s entrypoint
(`assets/musterbox/index` when sync-copied).

## `MusterBox` (Cocos `Component`)

The engine-facing host. Attach it to a persistent node, or resolve it from any
component:

```ts
import { MusterBox } from './musterbox/MusterBox';
const sdk = this.node.getComponent(MusterBox) ?? this.node.addComponent(MusterBox);
```

### Getters

| Member | Type | Notes |
|---|---|---|
| `isAvailable` | `boolean` | True when `window.MusterBoxWeb` (build-template facade) is present |
| `isReady` | `boolean` | True once `initialize()` succeeded |
| `isStarted` | `boolean` | True once `start()` succeeded |
| `version` | `string` | Adapter release version (mirrors `SDK_VERSION`, matches `package.json`) |

### Events

| Member | Signature | Notes |
|---|---|---|
| `on(kind, listener)` | `(kind: string, listener: (e: SdkEvent) => void) => () => void` | Subscribe to a delivery class or `'*'`; returns an unsubscribe fn |
| `off(kind, listener)` | `(kind: string, listener: (e: SdkEvent) => void) => void` | Remove a listener |
| `pollEvents(maximum = 10)` | `() => SdkEvent[]` | Manual outbox drain. Prefer `on()` — `update()` already drains per frame |

### Lifecycle

| Member | Type | Notes |
|---|---|---|
| `initialize(config)` | `async (config: MusterBoxConfig) => RuntimeStatus` | Idempotent while alive; loads the Wasm runtime |
| `start()` | `() => RuntimeStatus` | Starts the runtime; commands accepted |
| `shutdown()` | `() => void` | Graceful shutdown; releases the page-level singleton |
| `flush()` | `async () => void` | Drain pending JS-executor async work (test helper) |

### Session

| Member | Type | Notes |
|---|---|---|
| `authenticate(identifier, password)` | `async (id: string, pw: string) => SessionInfo` | Async (network) |
| `refresh()` | `async () => RuntimeStatus` | Rotate via stored refresh token |
| `logout()` | `async () => RuntimeStatus` | Server revocation + local cleanup |
| `getSessionStatus()` | `() => SessionStatus` | Typed projection `{ authenticated, session, state }` of runtime status |

### Gameplay

| Member | Type | Notes |
|---|---|---|
| `submitEvent(kind, payload)` | `(kind: string, payload: object \| JSON string) => SubmitResult` | `{ accepted: true }` or typed error |
| `tick()` | `() => TickResult` | Advance the manual-mode runtime one tick (requires `start()`) |

### Snapshot

| Member | Type |
|---|---|
| `getStatus()` | `() => RuntimeStatus` |
| `getDiagnostics()` | `() => Diagnostics` |

## Engine-agnostic core

These are importable without the `cc` module (used by the Node test suite):

- `LifecycleManager` (`./lifecycle`) — same surface as `MusterBox` minus the
  Component/event wiring, plus `getSessionStatus()`.
- `EventDispatcher` (`./events`) — `on/off/clear/emit/drain`.
- `bridge` (`./bridge`) — `DEFAULT_FACADE_NAME`, `isFacadeAvailable()`,
  `getFacadeName()` / `setFacadeName()`.
- `errors` (`./errors`) — `MusterBoxError`, `isMusterBoxErrorShape()`,
  `isMusterBoxError()`.
- `logging` (`./logging`) — `logInfo` / `logWarn` / `logError` → `cc.log` etc.
- `version` (`./version`) — `SDK_VERSION` (single source of truth).
- **Event helpers** (`./events`) — the pure narrowers: `getSdkEventTag`,
  `isKnownTag`, `isCommandProcessed`, `commandPayload`, `isTimerExecuted`,
  `timerTag`, `toPayload` (see `EVENTS.md`).

## Types

### `MusterBoxConfig`

```ts
{
  gameId: string;                    // required
  environment?: 'local' | 'sandbox' | 'staging' | 'production';
  baseUrl?: string;                  // control-plane override
  authBaseUrl?: string;
  credentialStore?: 'memory' | 'localStorage' | 'sessionStorage';
  eventQueueCapacity?: number;
  maxEventSizeBytes?: number;
  requestTimeoutMs?: number;
  shutdownTimeoutMs?: number;
  refreshThresholdPercent?: number;  // 10–95
  clockSkewGraceMs?: number;
  oneClick?: boolean;                // persistent (offline) refresh token
  deviceId?: string;  deviceName?: string;  deviceOs?: string;
  location?: string;
  wsUrl?: string;  wsHeartbeatIntervalMs?: number;  wsMaxReconnectAttempts?: number;
}
```

### `RuntimeStatus`

```ts
{
  initialized: boolean;
  state: 'uninitialized' | 'starting' | 'running' | 'degraded' | 'stopping' | 'stopped' | 'failed';
  started: boolean;
  healthStatus: 'healthy' | 'degraded' | 'unhealthy' | 'stopping' | 'stopped';
  environment: string;
  authenticated: boolean;
  session: SessionInfo | null;
  uptimeMs: number | null;
  version: string;
  credentialStore: CredentialStoreKind | null;
}
```

### `SdkEvent`

```ts
{ deliveryClass: 'critical' | 'operational' | 'diagnostic'; emittedAtMs: number; event: unknown }
```

`event` is the runtime's emitted payload (see `EVENTS.md`): a string tag
(e.g. `'session-opened'`), a `command-processed:<json>` echo string, or the
parsed command envelope `{ type, payload, emittedAtMs }`. The adapter forwards
it losslessly and never inspects it; decode it with the pure narrowers.

### Event tag types

`SdkEventTag` covers every tag the runtime emits today:

```ts
type SdkEventTag =
  | 'sdk-starting' | 'sdk-started' | 'configuration-accepted'
  | 'sdk-stopping' | 'sdk-stopped'                 // LifecycleEventTag
  | 'session-opened' | 'session-refreshed' | 'session-closed'
  | 'session-logout-failed'                         // SessionEventTag
  | 'event-queued'                                  // GameplayEventTag
  | 'command-processed' | 'timer-executed';
```

`SdkEventPayload` is the discriminated payload view produced by `toPayload()`.

### `SessionStatus`

```ts
{ authenticated: boolean; session: SessionInfo | null; state: RuntimeState }
```

### `SessionInfo`, `SubmitResult`, `TickResult`, `Diagnostics`

`SessionInfo` (`sessionId`, `gameId`, `accessTokenExpiresAtMs`,
`refreshTokenExpiresAtMs`, `issuedAtMs`), `SubmitResult`
(`{ accepted: boolean }`), `TickResult` (command/event/timer counters +
`has_more_work`), and `Diagnostics` (SDK version, lifecycle/health, queue
depths, worker/panic counters) — all relayed verbatim from the runtime.

## Errors

Every failure path throws `MusterBoxError { code, message }`. The adapter
surfaces the runtime's stable error codes **verbatim** (all 13 values of
`WasmErrorCode` in `crates/musterbox-wasm/src/error.rs`, e.g.
`initialization-failed`, `invalid-config`, `pipeline-full`,
`session-not-authenticated`, `transport-failed`, `backend-rejected`,
`refresh-failed`, `internal`). Adapter-local codes:

| Code | Meaning |
|---|---|
| `NOT_AVAILABLE` | `window.MusterBoxWeb` facade missing (build template not used) |
| `NOT_INITIALIZED` | Called before a successful `initialize()` |
| `NOT_STARTED` | `tick()` before `start()` |
| `INTERNAL` | Unmapped failure wrapped as `internal` |

The adapter performs **no argument validation** — argument/input validation is
SDK-owned and surfaces as runtime codes (e.g. `invalid-event-payload`,
`event-too-large`, `invalid-config`).

Use `isMusterBoxError(value)` to type-narrow, `isMusterBoxErrorShape(value)`
to check the `{ code, message }` shape.