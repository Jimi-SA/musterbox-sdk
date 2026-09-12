# MusterBox Unreal — C++ Guide

The adapter is three layers of C++ over the frozen C ABI (ADR-088):

```
Your C++ game code
      │  calls UMusterBoxFunctionLibrary / UMusterBoxSubsystem
      ▼
UMusterBoxSubsystem (Layer 3 — lifecycle wiring, outbox drain, delegates)
      │
      ▼
FMusterBoxNative    (Layer 2 — FString<->UTF-8 marshaling, ABI calls)
      │
      ▼
musterbox_ffi       (Layer 1 — the 23-symbol C ABI, SDK-owned)
```

## Headers

- `MusterBoxSubsystem.h` — the primary API (also Blueprint-exposed).
- `MusterBoxFunctionLibrary.h` — static accessors.
- `MusterBoxNative.h` — low-level ABI wrapper (for advanced/embedding use).
- `MusterBoxTypes.h` — `FMusterBoxEvent`, `FMusterBoxStatus`, `FMusterBoxError`,
  `FMusterBoxPurchaseEvent`, enums.

## Module setup

Add `"MusterBox"` to your module's `PublicDependencyModuleNames` in
`YourModule.Build.cs` and `#include "MusterBoxModule.h"`.

## Typical use

```cpp
#include "MusterBoxSubsystem.h"
#include "MusterBoxFunctionLibrary.h"
#include "MusterBoxTypes.h"

void AMyActor::BeginPlay()
{
    Super::BeginPlay();

    UMusterBoxSubsystem* MB = UMusterBoxFunctionLibrary::GetMusterBox(this);
    if (!MB)
    {
        UE_LOG(LogTemp, Error, TEXT("MusterBox unavailable"));
        return;
    }

    MB->OnAuthenticated.AddDynamic(this, &AMyActor::OnAuthenticated);
    MB->OnEventReceived.AddDynamic(this, &AMyActor::OnEvent);
    MB->OnError.AddDynamic(this, &AMyActor::OnError);

    MB->Initialize(TEXT("{\"environment\":\"sandbox\",\"game\":{\"id\":\"my-game\"}}"));
    MB->Start();
    MB->SubmitEvent(TEXT("level:started"), TArray<uint8>());
    MB->Authenticate(TEXT("player@example.com"), TEXT("..."));
}
```

## Threading contract (read this)

- **Game thread only.** Every `UMusterBoxSubsystem` method and every delegate
  fires on the game thread. UObjects must never be touched from the SDK worker
  threads — the adapter enforces this by draining the SDK outbox only in
  `Tick()` and by marshaling async results through the game-thread queue.
- **Polling, not callbacks** (ADR-025). The SDK never calls into Unreal; your
  game drains events at its own frame cadence.
- **Blocking (network) calls are async**: `Authenticate`, `Logout`,
  `RefreshSession`, and `PurchaseRequest/Verify/Report` dispatch to the worker
  pool and deliver on the game thread via `OnAuthenticated`,
  `OnLogoutComplete`, `OnSessionRefreshed`, and `OnPurchaseResult`. Do not call
  `Shutdown()` expecting a result to arrive synchronously — bind the delegates
  first, and note that `Shutdown()` waits (bounded) for in-flight workers
  before it frees the SDK handle.

### Async example

```cpp
MB->OnLogoutComplete.AddDynamic(this, &AMyActor::OnLogoutComplete);

// Asynchronous: completes on the game thread when server-side revocation
// finishes (the local session always ends, even if revocation fails).
MB->Logout();
```

## Using the low-level wrapper (advanced)

`FMusterBoxNative` mirrors Unity's `NativeBindings`/`NativeString` for cases
where you embed the ABI directly (e.g., a tool build or a second subsystem):

```cpp
#include "MusterBoxNative.h"

void* Handle = nullptr;
if (MusterBoxNative::Create(ConfigJson, Handle) == EMusterBoxNativeResult::Ok)
{
    MusterBoxNative::Start(Handle);
    // ... MusterBoxNative::Authenticate/SubmitEvent/PollEvent/GetStatus ...
    MusterBoxNative::Shutdown(Handle, 0);
    MusterBoxNative::Destroy(Handle); // free exactly once
}
```

Memory ownership is enforced by the wrapper: buffers returned from the ABI are
converted to `FString` and freed with the matching `musterbox_*_free` exactly
once; UTF-8 byte lengths are used throughout (never `TCHAR_TO_ANSI`).

## Diagnostics & logging

- `GetDiagnosticsJson()` returns the SDK's redacted diagnostics verbatim.
- The plugin logs to `LogMusterBox` (Verbose/Log/Warning/Error) mirroring SDK
  diagnostics; route it with `LogMusterBox`, `All` or `Fatal` filters.
- In the editor, **Tools > MusterBox > Open Diagnostics** shows the runtime
  ABI/SDK/protocol version and the live subsystem status without touching the
  SDK.

## Sample

`examples/unreal-basic/Source/DemoGame/Private/MusterBoxDemoActor.cpp` drives
the full lifecycle (including the asynchronous logout handshake);
`MusterBoxPurchaseDemoActor.cpp` walks the secure-purchase flow. For
Blueprint-only use, see `BLUEPRINT_GUIDE.md`; for the full purchase contract,
see `PURCHASES.md`.
