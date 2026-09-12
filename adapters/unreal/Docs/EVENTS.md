# MusterBox Unreal — Events

The SDK owns all event production, sequencing, batching, and queue management
(ADR-025). The Unreal adapter **only** drains the SDK outbox on the game thread
and forwards each event as an Unreal multicast delegate. Nothing is lost:
unknown tags still reach `OnEventReceived` with their raw JSON.

## How events arrive

1. The SDK runtime writes events into its outbox (it is never callback-driven;
   ADR-025 polling).
2. `UMusterBoxSubsystem::Tick()` (game thread) drains the outbox every frame via
   `musterbox_poll_event`, converts each event's JSON to an `FMusterBoxEvent`,
   and broadcasts it.
3. Known event tags additionally raise purpose-built delegates so Blueprints can
   react without parsing JSON.

No polling logic lives in game code; the ticker does it automatically. Use
`PollEvents(MaxEvents)` only for explicit manual drains (tools/automation).

## The `FMusterBoxEvent` shape

Every SDK event arrives through the FFI as a serde externally-tagged wrapper:

```json
{ "Lifecycle": { "state": "event", "message": "<sdk-tag>", "timestamp_ms": 123 } }
```

The adapter projects it losslessly:

| Field | Meaning |
|---|---|
| `EventType` | Outer serde tag (`Lifecycle`, `Session`, `Pipeline`, …) — Unity `SdkEventParser` parity |
| `Message` | The real SDK tag from the inner `message` field, e.g. `session-authenticated` |
| `TimestampMs` | SDK event timestamp |
| `PayloadJson` | The raw event JSON, preserved verbatim |

## Delegate surface

| Delegate | Payload | Raised when |
|---|---|---|
| `OnSdkInitialized` | — | `Initialize(config)` succeeded |
| `OnSdkStarted` | — | `Start()` succeeded |
| `OnSdkStopped` | — | `Shutdown()` completed |
| `OnSessionChanged` | `bool bAuthenticated` | `session-authenticated` / `session-logged-out` / `session-expired` |
| `OnSessionRefreshed` | `bool bRefreshed` | `session-refreshed` / `session-expired`, or async refresh completion |
| `OnEventReceived` | `FMusterBoxEvent` | **every** polled event (lossless catch-all) |
| `OnStatusUpdated` | `FMusterBoxStatus` | rate-limited status refresh (every 600 ticks) |
| `OnError` | `FMusterBoxError` | any non-OK FFI status (`Code`/`Message`) |
| `OnPurchaseEvent` | `FMusterBoxPurchaseEvent` | purchase-domain event tags (`purchase*`) |
| `OnPurchaseResult` | `FMusterBoxPurchaseResult` | async purchase relay completion |
| `OnAuthenticated` | `(bool, SessionId)` | async `Authenticate` completion |
| `OnLogoutComplete` | `bool bSuccess` | async `Logout` completion |

## SDK event tags

The SDK core emits the following tags through the FFI (ABI 1.2.0). The adapter
maps them to delegates as shown; the `OnEventReceived` catch-all fires for every
tag regardless.

| SDK tag (`Message`) | Adapter reaction |
|---|---|
| `sdk-starting` | `OnEventReceived` |
| `sdk-started` | `OnEventReceived` (+ `OnSdkStarted` when `Start()` returns OK) |
| `configuration-accepted` | `OnEventReceived` |
| `session-authenticated` | `OnSessionChanged(true)` |
| `session-refreshed` | `OnSessionRefreshed(true)` |
| `session-expired` | `OnSessionRefreshed(false)` + `OnSessionChanged(false)` |
| `session-logged-out` | `OnSessionChanged(false)` |
| `purchase*` (purchase domain) | `OnPurchaseEvent` + `OnEventReceived` |
| anything else (future tags) | `OnEventReceived` only — lossless passthrough |

## Common workflows

### Catch every event (diagnostics / analytics)

```cpp
MusterBox->OnEventReceived.AddDynamic(this, &ThisClass::OnEvent);

void ThisClass::OnEvent(const FMusterBoxEvent& Event)
{
    UE_LOG(LogTemp, Log, TEXT("event %s / %s (%lld ms)"),
        *Event.EventType, *Event.Message, Event.TimestampMs);
    // Event.PayloadJson holds the raw event JSON.
}
```

### React to session changes

```cpp
MusterBox->OnSessionChanged.AddDynamic(this, &ThisClass::OnSessionChanged);

void ThisClass::OnSessionChanged(bool bAuthenticated)
{
    // Show/hide the auth UI, gate purchases, etc.
}
```

### React to purchase events

```cpp
MusterBox->OnPurchaseEvent.AddDynamic(this, &ThisClass::OnPurchaseEvent);

void ThisClass::OnPurchaseEvent(const FMusterBoxPurchaseEvent& Purchase)
{
    // Purchase.EventType + Purchase.PayloadJson, forwarded verbatim.
    // The SDK owns all purchase semantics (see docs/unreal/PURCHASES.md).
}
```

### Blueprint

Bind any of the `BlueprintAssignable` delegates in the subsystem (event
`Assignable` nodes) or use the async nodes for one-shot completion. The
`Event Received` delegate is the universal catch-all.

## Submission

`SubmitEvent(EventType, Payload)` enqueues an event into the SDK (game thread,
non-blocking) and returns the assigned event id. The SDK owns delivery, retries,
and batching.

```cpp
const FString EventId = MusterBox->SubmitEvent(TEXT("level:completed"),
    TArray<uint8>({ /* payload bytes */ }));
```

## Boundary guarantees (enforced)

- The adapter performs **no** event sequencing, batching, queue management, or
  protocol parsing — it forwards one event at a time from the SDK outbox
  (ADR-025/083).
- No polling logic is duplicated: the ticker drains the outbox; game code never
  calls into the FFI directly.
- Unknown/future tags are never dropped — `OnEventReceived` is lossless.

## See also

- `docs/unreal/AUTHENTICATION.md` — session tag details.
- `docs/unreal/PURCHASES.md` — purchase events and the async relays.
- `examples/unreal-events/` — sample project demonstrating event binding.
