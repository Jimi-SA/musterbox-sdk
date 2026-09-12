# MusterBox Unreal — API Reference

Applies to the **MusterBox** UE 5.3+ plugin, SDK 1.0.0, C ABI **1.2.0**
(23 symbols). This is the complete public surface: the GameInstance subsystem,
the static function library, the four Blueprint async nodes, and every exposed
type/delegate. All delegates and Blueprint-visible methods are game-thread
safe; blocking SDK work runs on worker threads (never blocks the game thread).

Guides: [CONFIGURATION.md](CONFIGURATION.md) · [AUTHENTICATION.md](AUTHENTICATION.md) ·
[EVENTS.md](EVENTS.md) · [PURCHASES.md](PURCHASES.md) ·
[QUICKSTART.md](QUICKSTART.md) · [BLUEPRINT_GUIDE.md](BLUEPRINT_GUIDE.md).

## 1. Subsystem: `UMusterBoxSubsystem`

GameInstance subsystem. Obtain it with
`UMusterBoxFunctionLibrary::GetMusterBox(WorldContext)` (Blueprint:
`Get MusterBox`).

### Lifecycle

| Method | Signature | Notes |
|---|---|---|
| `Initialize` | `bool Initialize(const FString& ConfigJson)` | Creates the SDK. `ConfigJson` must carry `schema_version` and `game.game_id`; schema errors surface via `OnError`. No-op if already initialized. |
| `Start` | `bool Start()` | Starts the SDK runtime (background threads). |
| `Shutdown` | `bool Shutdown(EMusterBoxShutdownMode Mode = Graceful)` | `Graceful` waits for the SDK to drain; `Immediate` aborts. Waits for in-flight workers (bounded) before freeing the handle. |
| `IsAvailable` | `bool` (Pure) | Module loaded and ABI-gated (`0x00010200`). |
| `IsInitialized` | `bool` (Pure) | SDK created via `Initialize`. |

### Session

| Method | Signature | Notes |
|---|---|---|
| `Authenticate` | `void Authenticate(Identifier, Password)` | Async. Result via `OnAuthenticated` (or the async node). Failure detail via `OnError`. |
| `Logout` | `void Logout()` | Async. Completion via `OnLogoutComplete` + `OnSessionChanged(false)`; errors via `OnError`. Local state always cleared. |
| `RefreshSession` | `void RefreshSession()` | Async. `OnSessionRefreshed(true)` = token refreshed, `false` = expired / nothing to do (re-authenticate). |
| `GetSessionStatus` | `FMusterBoxSessionStatus` (Pure) | Projected SDK status. **No token material** (ADR-082). |
| `GetSessionStatusJson` | `FString` (Pure) | Raw `{"authenticated","has_valid_token","game_id","session_id"}` JSON. |

### Secure purchases (ABI 1.2.0)

All three are async relays — request JSON in, outcome JSON out. The SDK owns
pre-flight, the PIN session, and the endpoint contract.

| Method | Async result |
|---|---|
| `PurchaseRequest(RequestJson)` | `OnPurchaseResult` → `{ "ready": true, "session": {...} }` or `{ "ready": false, "blocked": true, ... }` |
| `PurchaseVerify(VerifyJson)` | `{ "valid": true, "payload": {...} }` / `{ "valid": false, "wrong_pin" ... }` / `{ "valid": false, "failed" ... }` |
| `PurchaseReport(ReportJson)` | `{ "reported": true }` |

Unauthenticated relays fail honestly with FFI error **code 8**
(`SessionNotAuthenticated`) — success is never fabricated.

### Events

| Method | Signature | Notes |
|---|---|---|
| `SubmitEvent` | `FString(EventType, const TArray<uint8>& Payload)` | Returns the assigned event id. |
| `PollEvents` | `int32(MaxEvents)` | Manually drains the SDK outbox (the ticker does this automatically). Returns the number drained. |

### Status / diagnostics

| Method | Signature |
|---|---|
| `GetStatusJson` | `FString` (Pure) |
| `GetStatus` | `FMusterBoxStatus` (Pure) |
| `GetDiagnosticsJson` | `FString` (Pure) |
| `GetDiagnostics` | `FMusterBoxDiagnostics` (Pure) |
| `GetSDKVersion` | `FString` (Pure) |

## 2. Static library: `UMusterBoxFunctionLibrary`

| Function | Signature | Notes |
|---|---|---|
| `GetMusterBox` | `UMusterBoxSubsystem* (WorldContext)` (Pure) | Blueprint-safe accessor. |
| `IsRuntimeAvailable` | `bool (WorldContext)` (Pure) | Runtime loaded and ABI-matching. |
| `LoadConfigFromFile` | `bool(FilePath, OutConfigJson, OutError)` | Pure file I/O; the SDK owns schema validation. |

## 3. Blueprint async nodes

Each node exposes Success/Failure output pins. `Failure` carries a real
`FMusterBoxError` (FFI `code`/`message`) captured from `OnError` during the
node's pending window.

| Node | Success pin | Failure pin |
|---|---|---|
| `Async Authenticate` | `(bSuccess: bool, SessionId: FString)` | `FMusterBoxError` |
| `Async Refresh Session` | `(bRefreshed: bool)` — `false` = expired / nothing to do | `FMusterBoxError` (only when the SDK rejected the call) |
| `Async Purchase` | `FMusterBoxPurchaseResult` | `FMusterBoxError` (incl. code 8) |
| `Async Logout` | none | `FMusterBoxError` |

## 4. Delegate surface (all `BlueprintAssignable`)

| Delegate | Payload | Raised when |
|---|---|---|
| `OnSdkInitialized` | — | `Initialize` succeeded |
| `OnSdkStarted` | — | `Start` succeeded |
| `OnSdkStopped` | — | `Shutdown` completed |
| `OnSessionChanged` | `bool bAuthenticated` | Auth success/failure, `session-expired`, `session-logged-out` |
| `OnSessionRefreshed` | `bool bRefreshed` | `session-refreshed` / `session-expired` event, or async refresh completion |
| `OnEventReceived` | `FMusterBoxEvent` | Any SDK event (lossless; unknown tags still delivered) |
| `OnStatusUpdated` | `FMusterBoxStatus` | Rate-limited status refresh |
| `OnError` | `FMusterBoxError` | Any FFI/SDK failure (`code`/`message`) |
| `OnPurchaseEvent` | `FMusterBoxPurchaseEvent` | Purchase-domain events from the SDK |
| `OnPurchaseResult` | `FMusterBoxPurchaseResult` | Async purchase relay completion |
| `OnAuthenticated` | `(bSuccess, SessionId)` | Async `Authenticate` completion |
| `OnLogoutComplete` | `bool bSuccess` | Async `Logout` completion |

## 5. Types

### Enums

- `EMusterBoxShutdownMode` — `Graceful` (0) / `Immediate` (1).
- `EMusterBoxPurchaseRelay` — `Request` (0) / `Verify` (1) / `Report` (2).
- `EMusterBoxNativeResult` — internal FFI result enum (`Ok`/`Error`/`NullHandle`/
  `InvalidArgument`/`PanicCaught`).

### Structs

- **`FMusterBoxError`** — `Code: uint32`, `Message: FString`. Straight from the
  FFI status; never synthesized.
- **`FMusterBoxEvent`** — `EventType` (outer serde tag), `Message` (inner SDK
  tag), `TimestampMs`, `PayloadJson` (raw, lossless).
- **`FMusterBoxStatus`** — `State`, `bSessionAuthenticated`, `QueueDepth`,
  `EventQueueDepth`, `UptimeMs`, `PipelineStatus`, `RawJson`.
- **`FMusterBoxDiagnostics`** — full `DiagnosticsSnapshot` projection:
  `SdkVersion`, `ProtocolVersion`, `RuntimeMode`, `LifecycleState`,
  `HealthStatus`, queue capacities/depths, `WorkerCount`, `WorkersRunning`,
  `WorkersFailed`, `RestartCount`, `PanicCount`, `LastFailureCode`,
  `StartedAtMs`, `UptimeMs`, `bCancellationRequested`.
- **`FMusterBoxSessionStatus`** — `bAuthenticated`, `bHasValidToken`,
  `GameId`, `SessionId`. No tokens (ADR-082).
- **`FMusterBoxPurchaseEvent`** — `EventType`, `PayloadJson`.
- **`FMusterBoxPurchaseResult`** — `bOk`, `Json` (SDK outcome), `Error`.

## 6. Editor

`FMusterBoxEditorModule` (`MusterBoxEditor`) adds `Tools → MusterBox`, a Slate
diagnostics window showing runtime availability, ABI version, and SDK/protocol
versions. `OpenDiagnosticsWindow()` / `CloseDiagnosticsWindow()` are callable
from C++.

## 7. Threading contract

- Blocking SDK calls (`Authenticate`, `RefreshSession`, `Logout`, the three
  purchase relays) run on pooled worker threads; results are marshaled to the
  game thread via the ticker. No UObject is touched off the game thread.
- The SDK outbox is drained every tick (ADR-025 polling). `PollEvents` is an
  explicit manual drain for tools/automation.
- `Shutdown` waits (bounded, 30 s) for in-flight workers before freeing the
  native handle — safe to call at any point in the game loop.
