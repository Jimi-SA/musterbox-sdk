# MusterBox Unreal — Quickstart

This guide takes you through the full lifecycle in under two minutes:
**Initialize → Start → Authenticate → SubmitEvent → PollEvents → Logout →
Shutdown**. The SDK owns all logic; the adapter relays (ADR-088).

## Step 0 — prerequisites

Complete `docs/unreal/INSTALL.md` (plugin + native library installed, ABI gate
green in the log).

## Step 1 — get the subsystem

From any C++ class or Blueprint:

```cpp
#include "MusterBoxSubsystem.h"
#include "MusterBoxFunctionLibrary.h"

UMusterBoxSubsystem* MusterBox = UMusterBoxFunctionLibrary::GetMusterBox(this);
```

Blueprint: `Get MusterBox` (from the `MusterBox` function library) or
`Get GameInstance Subsystem → MusterBox`.

## Step 2 — initialize + start

```cpp
const FString Config = TEXT("{\"schema_version\":1,\"game\":{\"game_id\":\"my-game\",\"environment\":\"sandbox\"}}");
MusterBox->Initialize(Config);
MusterBox->Start();
```

- `Initialize` refuses to run without an ABI-version match.
- Config schema is the SDK's (`[game][sdk][auth][session][websocket][transport]
  [events][diagnostics]`); the adapter does not validate it — the SDK does. See
  `docs/unreal/CONFIGURATION.md`.

## Step 3 — authenticate

```cpp
// Asynchronous: never blocks the game thread.
MusterBox->OnAuthenticated.AddDynamic(this, &ThisClass::OnAuthenticated);
MusterBox->Authenticate(Identifier, Password);
```

Or use the Blueprint async node `Async Authenticate` (Success/Failure pins).
On success you receive the SDK session id. The SDK owns all token state
(ADR-082) — tokens never appear in Unreal.

## Step 4 — submit an event

```cpp
const FString EventId = MusterBox->SubmitEvent(TEXT("level:completed"),
    TArray<uint8>({ /* arbitrary payload bytes */ }));
```

## Step 5 — receive events

Bind `OnEventReceived` (Blueprint `Assignable`). The subsystem drains the SDK
outbox on the game thread every frame and forwards `FMusterBoxEvent`
(`EventType`, `TimestampMs`, `PayloadJson`):

```cpp
MusterBox->OnEventReceived.AddDynamic(this, &ThisClass::OnEvent);
// void OnEvent(const FMusterBoxEvent& Event);
```

SDK lifecycle/session events are additionally surfaced as
`OnSdkInitialized/OnSdkStarted/OnSdkStopped`, `OnSessionChanged(bool)`,
`OnSessionRefreshed(bool)`, `OnLogoutComplete(bool)`, `OnError`,
`OnStatusUpdated`, and `OnPurchaseEvent` / `OnPurchaseResult`. Event reference:
`docs/unreal/EVENTS.md`; authentication in depth: `docs/unreal/AUTHENTICATION.md`.

## Step 6 — logout + shutdown

```cpp
// Logout is asynchronous (server-side revocation): bind OnLogoutComplete.
MusterBox->OnLogoutComplete.AddDynamic(this, &ThisClass::OnLogoutComplete);
MusterBox->Logout();
// void OnLogoutComplete(bool bSuccess);

// Wait for the logout worker to land, then:
MusterBox->Shutdown(EMusterBoxShutdownMode::Graceful);
```

`Shutdown` is idempotent and waits (bounded) for in-flight workers before
freeing the SDK handle; the subsystem `Deinitialize()` guarantees
shutdown+destroy on game exit even if you never call it.

## Full C++ example

See `examples/unreal-basic/Source/DemoGame/Private/MusterBoxDemoActor.cpp`
(lifecycle + async logout) and `MusterBoxPurchaseDemoActor.cpp`
(secure-purchase flow). Purchase relay details: `docs/unreal/PURCHASES.md`.

## Blueprint-only

`docs/unreal/BLUEPRINT_GUIDE.md` walks the same lifecycle with nodes only.
