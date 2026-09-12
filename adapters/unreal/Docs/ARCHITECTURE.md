# MusterBox Unreal Engine Adapter — Architecture

**Version:** 1.0.0 (in lockstep with the SDK)
**Applies to:** UE 5.3+ (C++), Blueprints
**Status:** Accepted (ADR-088)
**Boundary:** Adapter is a presentation-only relay (ADR-081 Layer 3, ADR-083).
Zero SDK business logic exists inside Unreal.

---

## 1. Principles

1. **Single source of truth.** The SDK core (`musterbox-sdk`) owns session
   state, tokens, transport, retries, protocol parsing, purchase orchestration,
   storage, and diagnostics. Unreal owns none of it.
 2. **Same runtime as every adapter.** The native Unreal path binds the exact
    same C ABI (`musterbox_ffi`, 23 symbols, ABI 1.2.0) used by the Unity
   adapter; an Unreal HTML5 target (future) binds the same certified wasm
   runtime via the JSON-string bridge contract used by Godot/Cocos/Unity WebGL.
3. **Polling, never callbacks** (ADR-025). SDK workers never invoke Unreal
   code. The game thread drains the event outbox each frame.
4. **Game-thread affinity.** Every UObject interaction happens on the game
   thread. Network/worker threads only marshal into plain C++ buffers.
5. **ABI gate.** At module load the adapter compares `musterbox_abi_version()`
   against `MBX_ABI_VERSION` (0x00010200) and refuses to run on mismatch.

## 2. Plugin layout (Epic conventions)

```
adapters/unreal/
├── MusterBox.uplugin                 # plugin descriptor (Runtime + Editor modules)
├── Source/
│   ├── MusterBox/                    # Runtime module (loads on game/target)
│   │   ├── MusterBox.Build.cs
│   │   ├── Public/
│   │   │   ├── MusterBoxModule.h             # FMusterBoxModule
│   │   │   ├── MusterBoxSubsystem.h          # UMusterBoxSubsystem (UGameInstanceSubsystem)
│   │   │   ├── MusterBoxNative.h             # C ABI wrapper (FMusterBoxNative)
│   │   │   ├── MusterBoxTypes.h              # USTRUCTs: FMusterBoxEvent/Status/Error/Result
│   │   │   ├── MusterBoxFunctionLibrary.h    # static Blueprint entry points
│   │   │   └── MusterBoxAsyncActions.h       # BlueprintAsyncActionBase subclasses
│   │   └── Private/
│   │       ├── MusterBoxModule.cpp
│   │       ├── MusterBoxSubsystem.cpp
│   │       ├── MusterBoxNative.cpp
│   │       ├── MusterBoxFunctionLibrary.cpp
│   │       └── MusterBoxAsyncActions.cpp
│   └── MusterBoxEditor/               # Editor module (read-only diagnostics)
│       ├── MusterBoxEditor.Build.cs
│       ├── Public/MusterBoxEditorModule.h
│       └── Private/
│           └── MusterBoxEditorModule.cpp          # Tools > MusterBox panel
├── ThirdParty/
│   └── MusterBoxSDK/                  # prebuilt C ABI per platform
│       ├── include/musterbox_ffi.h
│       └── lib/<platform>/...         # pulled from dist/native/<triple> by packaging
├── Content/                           # plugin content (icons, example maps)
├── Resources/                         # plugin icons (Icon128.png, Icon128.png)
├── Docs/                              # INSTALL, QUICKSTART, BLUEPRINT_GUIDE, CPP_GUIDE, PURCHASES, PLUGIN_GUIDE
├── Examples/                          # unreal-basic sample source pointer
└── Tests/                             # automation test source (AutomationSpec)
```

Runtime code never `#include`s Unreal editor headers; the Editor module may
depend on the Runtime module, never vice-versa (ADR-081 dependency flow).

## 3. Layer map

```
┌─────────────────────────────────────────────────────────────┐
│  Unreal Game Code  (C++ or Blueprint)                       │
│  calls UMusterBoxFunctionLibrary / UMusterBoxSubsystem,     │
│  binds multicast delegates                                   │
├─────────────────────────────────────────────────────────────┤
│  Layer 3 — UMusterBoxSubsystem + FMusterBoxModule (adapter) │
│  - lifecycle wiring (Initialize/Start/Auth/…/Shutdown)      │
│  - per-frame outbox drain (game thread)                     │
│  - JSON-tag → FMusterBoxEvent shape translation             │
│  - delegate broadcast, UTF-8 marshaling                     │
│  - ABI version gate, logging to LogMusterBox                │
│  (NO business logic: no retries, no tokens, no HTTP,        │
│   no state machines, no protocol parsing)                   │
├─────────────────────────────────────────────────────────────┤
│  Layer 2 — FMusterBoxNative (C ABI wrapper)                 │
│  - calls the 23 musterbox_* extern "C" symbols              │
│  - FString <-> UTF-8 conversion, buffer ownership/free      │
│  - zero logic; identical shape to Unity's NativeBindings    │
├─────────────────────────────────────────────────────────────┤
│  Layer 1 — musterbox_ffi (C ABI)                            │
│  - opaque handle, JSON buffers, panic containment           │
├─────────────────────────────────────────────────────────────┤
│  Layer 0 — SDK core (Rust) — owns everything                │
└─────────────────────────────────────────────────────────────┘
```

## 4. Runtime module responsibilities

### 4.1 `FMusterBoxModule` (IModuleInterface)
- `StartupModule`: gate the ABI version (`musterbox_abi_version()` == 0x00010200);
  if missing/mismatched, log `LogMusterBox` error and mark unavailable.
- `ShutdownModule`: ensure the subsystem is deinitialized; never leak a handle.
- Exposes `static FMusterBoxModule& Get()`.
- Log category `LogMusterBox` (Verbose/Log/Warning/Error) declared here.

### 4.2 `UMusterBoxSubsystem` (UGameInstanceSubsystem + FTickableGameObject)
Owns the single SDK handle per GameInstance. API (all BlueprintCallable):

| Method | FFI call | Thread |
|---|---|---|
| `Initialize(FString ConfigJson)` | `create` (after ABI gate) | game thread |
| `Start()` | `start` | game thread |
| `Authenticate(id, pw)` | `authenticate` | **async worker → game thread** |
| `RefreshSession()` | `refresh_session` | **async worker → game thread** |
| `Logout()` | `logout` | **async worker → game thread** |
| `GetSessionStatus()` | `get_session_status` | game thread |
| `PurchaseRequest/Verify/Report(json)` | `purchase_*` | **async worker → game thread** |
| `SubmitEvent(type, payloadBytes)` | `submit_event` | game thread |
| `PollEvents(int32 MaxEvents)` | `poll_events` | game thread |
| `GetStatus()` / `GetDiagnostics()` | `get_status` / `get_diagnostics` | game thread |
| `Tick(float)` | drain `poll_event` loop + pending results | game thread |
| `Shutdown(EMusterBoxShutdownMode)` | `shutdown` + `destroy` (bounded wait) | game thread |
| `IsAvailable()` / `IsInitialized()` | — | game thread |

The subsystem is `FTickableGameObject`: its `Tick()` is the only place the
outbox is drained, guaranteeing UObject safety. New dispatches are refused once
the SDK is torn down.

**Handle safety.** Workers hold the raw `SdkHandle`, so `DestroySdk()` waits
(bounded, 30 s) for `AsyncOpsInFlight` to drain before calling `destroy`;
`Shutdown()` waits the same way before the native flush so a graceful flush
never races an in-flight purchase/refresh call.

### 4.3 `FMusterBoxNative` — C ABI wrapper
Mirrors the 23 symbols; converts `FString`↔UTF-8 (byte lengths, never
`TCHAR_TO_ANSI`), converts returned `MusterBoxBuffer`/`MusterBoxString` to
`FString`, always frees owned buffers with the matching free function exactly
once, and maps `MusterBoxFfiResult` to `EMusterBoxNativeResult`.

## 5. Async task model

- **Synchronous, fast, game-thread:** start/shutdown/submit_event/
  poll_events/get_status/get_diagnostics/refresh-status/tick. These enqueue
  into the SDK and return immediately or return small JSON.
- **Blocking (network) → async:** `authenticate`, `logout`, `refresh_session`,
  and the three `purchase_*` relays dispatch to the Unreal worker pool
  (`Async(EAsyncExecution::ThreadPool, …)`). The worker calls the FFI function,
  copies the raw result into a plain pending-result struct, and hands it back
  via `AsyncTask(ENamedThreads::GameThread, …)`.
- **Result delivery:** the subsystem keeps per-operation `TArray`s
  (`FPendingAuthResult`, `FPendingRefreshResult`, `FPendingPurchaseResult`,
  `FPendingLogoutResult`) drained in `Tick()` on the game thread. On drain it
  broadcasts the matching delegate. No UObject is touched off the game thread.
- This is the exact analogue of Unity's `ThreadDispatcher` (ConcurrentQueue
  drained in `Update()`).
- **Shutdown ordering:** `Shutdown()` waits for in-flight workers, then flushes
  the SDK, then `DestroySdk()` waits again and frees the handle. `Deinitialize()`
  routes through the same path, so a GameInstance teardown never leaves a
  dangling worker handle.

## 6. Event dispatcher (Unreal delegates)

SDK events arrive through the FFI as serde externally-tagged JSON
(`{"Lifecycle":{"state":"event","message":"<tag>","timestamp_ms":N}}`). The
outer serde tag is exposed as `EventType` (Unity `SdkEventParser` parity); the
real SDK tag lives in the inner `message` field and is surfaced as
`FMusterBoxEvent.Message` (24B F2 fix — classifying on the outer tag was dead
code). ABI 1.2.0 emits exactly seven tags: `sdk-starting`, `sdk-started`,
`configuration-accepted`, `session-authenticated`, `session-refreshed`,
`session-expired`, `session-logged-out`. The subsystem maps the `message` tag
to delegates and keeps unknown tags flowing to `OnEventReceived` losslessly:

| Delegate | Payload | Raised on |
|---|---|---|
| `OnSdkInitialized` | — | `initialize` succeeds |
| `OnSdkStarted` / `OnSdkStopped` | — | `start` / `shutdown` completes |
| `OnSessionChanged` | `bool bAuthenticated` | `session-authenticated` / `session-logged-out` / `session-expired` |
| `OnSessionRefreshed` | `bool bRefreshed` | `session-refreshed` / refresh worker result |
| `OnLogoutComplete` | `bool bSuccess` | logout worker result (session always ends) |
| `OnEventReceived` | `FMusterBoxEvent` | every polled event |
| `OnStatusUpdated` | `FMusterBoxStatus` | `get_status` polled on a ticker |
| `OnError` | `FMusterBoxError` | any non-OK `MusterBoxFfiStatus` |
| `OnPurchaseEvent` | `FMusterBoxPurchaseEvent` | purchase domain events |
| `OnPurchaseResult` | `FMusterBoxPurchaseResult` | purchase relay worker result |

Delegates are `BlueprintAssignable` multicast dynamic delegates. The adapter
**duplicates no state**: it holds only the handle + initialized flag; session
truth lives in the SDK.

## 7. Lifecycle (matches every adapter)

```
Initialize(config) ──► Start ──► Authenticate ──► Running ──► SubmitEvent
      │                 │            │                            │
      └──► Shutdown(mode) ◄──────────┴───────── PollEvents ◄──────┘
                    │
                    └──► Destroy(handle)
```

- `Initialize` refuses to run without an ABI-version match.
- `Shutdown` is idempotent; the subsystem `Deinitialize()` guarantees
  shutdown+destroy even if the game never calls it.

## 8. Boundary enforcement

`scripts/check-sdk-boundaries.sh` is extended to scan `adapters/unreal/`:

- no `musterbox`-internal HTTP/WebSocket symbols (`reqwest`, `httplib`, …) — a
  C++ adapter literally cannot declare a Rust crate, so this is a no-op guard
  for the C++ sources.
- no backend endpoint literals (`api/v1`, `user/login`, `auth/validate`,
  `user/s/logout`) outside comments in `.cpp/.h`.
- no secure-purchase endpoint tokens (`pin-session`, `x-secure-session`,
  `security/events`).
- no `FArchive`/file-based token persistence in the adapter.

## 9. Diagnostics & logging

- `LogMusterBox` mirrors SDK diagnostics levels: Verbose (frame drains, JSON
  payloads), Log (lifecycle transitions), Warning (recoverable FFI errors),
  Error (ABI mismatch, PANIC_CAUGHT, leaks).
- `GetDiagnostics()` returns the SDK's redacted diagnostics JSON verbatim;
  the adapter does not interpret it.

## 10. Platform split

- **Desktop/console/mobile (native):** `musterbox_ffi` via `ThirdParty/`
  prebuilt libs (from `dist/native/<triple>/`), static-link in the Runtime
  module. ABI gate at load.
- **HTML5 (future):** bind the certified wasm runtime (`@musterbox/sdk-wasm`)
  through the JSON-string bridge contract (ADR-087). Not built in 24A; the
  C++/Blueprint surface stays identical (documented in INSTALL).
