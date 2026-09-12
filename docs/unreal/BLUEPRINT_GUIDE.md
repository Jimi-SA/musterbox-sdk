# MusterBox Unreal — Blueprint Guide

Every public SDK function is exposed to Blueprints through
`UMusterBoxSubsystem` (BlueprintCallable/Pure) and `UMusterBoxFunctionLibrary`
(static accessors). No Blueprint ever touches a native pointer.

## Get the subsystem

- `Get MusterBox (WorldContext)` from the **MusterBox** function library — the
  recommended entry point.
- Or: `Get Game Instance` → `Get Game Instance Subsystem` → `MusterBox`.

## Lifecycle nodes

| Node | Kind | Notes |
|---|---|---|
| `Initialize (ConfigJson)` | Callable | Fails if ABI mismatch or runtime missing |
| `Start` | Callable | |
| `Shutdown (Mode)` | Callable | Graceful / Immediate |
| `Is Initialized` / `Is Available` | Pure | |
| `Get Status` | Pure | Returns `FMusterBoxStatus` |
| `Get Status Json` / `Get Diagnostics Json` | Pure | Raw SDK JSON (redacted) |
| `Get SDK Version` | Pure | e.g. `1.0.0` |

## Session

- `Authenticate (Identifier, Password)` — async. Bind `OnAuthenticated` or use
  the **`Async Authenticate`** node:

  ```
  Async Authenticate → (Success pin) → FMusterBoxAuthResultDelegate
                     → (Failure pin) → FMusterBoxErrorDelegate
  ```

- `Logout` — async. Bind `OnLogoutComplete` (fires on the game thread; the
  local session always ends even if server-side revocation fails) or use the
  **`Async Logout`** node.
- `Refresh Session` — async. Bind `OnSessionRefreshed` (`bool bRefreshed`) or
  use the **`Async Refresh Session`** node; `{"refreshed":false}` is a
  legitimate outcome (nothing to refresh), never an error.
- `Get Session Status` — Pure. Returns `FMusterBoxSessionStatus`
  (`bAuthenticated`, `bHasValidToken`, `GameId`, `SessionId`) — never tokens
  (ADR-082).

## Purchases (secure-PIN flow)

The `purchase_request / verify / report` relays are **async**. Use the
**`Async Purchase`** node and select the relay:

```
Async Purchase → (Relay: Request | Verify | Report, RequestJson)
              → (Result pin) → FMusterBoxPurchaseResultDelegate
              → (Error pin)  → FMusterBoxErrorDelegate
```

- `FMusterBoxPurchaseResult` carries `bOk`, the SDK's JSON reply (verbatim),
  and `FMusterBoxError` when the relay fails honestly (e.g. code 8
  `SessionNotAuthenticated` when there is no session — the SDK never
  fabricates success).
- The SDK owns the endpoint contract and the one-time PIN session; the adapter
  only relays JSON. Full flow in `PURCHASES.md`.

## Events

| Node | Payload |
|---|---|
| `Submit Event (EventType, PayloadBytes)` | Returns event id `FString` |
| `Poll Events (MaxEvents)` | Returns count; drains the SDK outbox |
| `On Event Received` delegate | `FMusterBoxEvent` |
| `On Session Changed` delegate | `bool bAuthenticated` |
| `On Session Refreshed` delegate | `bool bRefreshed` |
| `On Logout Complete` delegate | `bool bSuccess` |
| `On Sdk Initialized / Started / Stopped` delegates | — |
| `On Error` delegate | `FMusterBoxError { Code, Message }` |
| `On Status Updated` delegate | `FMusterBoxStatus` |
| `On Purchase Event` delegate | `FMusterBoxPurchaseEvent` |
| `On Purchase Result` delegate | `FMusterBoxPurchaseResult` |

Bind delegates in `BeginPlay` (or an event graph `Event BeginPlay` → `Bind
Event to On ...`). Delegates fire only on the game thread, so Blueprint logic
is always thread-safe.

## Blueprint types

- `FMusterBoxEvent` — `EventType` (outer serde tag, e.g. `Lifecycle`),
  `Message` (the real SDK tag, e.g. `session-authenticated`), `TimestampMs`
  (int64), `PayloadJson` (FString).
- `FMusterBoxStatus` — `State`, `bSessionAuthenticated`, `QueueDepth`,
  `EventQueueDepth`, `UptimeMs`, `PipelineStatus`, `RawJson`.
- `FMusterBoxSessionStatus` — `bAuthenticated`, `bHasValidToken`, `GameId`,
  `SessionId`.
- `FMusterBoxError` — `Code` (int32), `Message` (FString).
- `EMusterBoxShutdownMode` — `Graceful`, `Immediate`.
- `EMusterBoxPurchaseRelay` — `Request`, `Verify`, `Report`.

Payload bytes are passed as a `TArray<uint8>`; to submit JSON from Blueprint,
convert your string with `String To Bytes` (UTF-8) — the SDK interprets payload
as arbitrary bytes.

## Example graph (BasicIntegration)

```
Event BeginPlay
 ├─ Get MusterBox → Initialize("{\"environment\":\"sandbox\",...}")
 ├─ Bind Event to OnAuthenticated → (Success → print "authenticated")
 ├─ Start
 └─ Authenticate(Identifier, Password)
```

## Notes

- The adapter is a relay: Blueprint nodes map 1:1 onto the SDK surface. There
  is no retry/queue/state logic in Blueprints or in the plugin (ADR-088).
- For a full C++ walkthrough see `docs/unreal/CPP_GUIDE.md`.
