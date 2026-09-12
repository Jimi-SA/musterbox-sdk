# MusterBox Unreal Engine Adapter

Thin, presentation-only Unreal Engine 5 adapter for the MusterBox SDK. It is a
**pure translation layer**: every call relays to the certified C ABI
(`musterbox_ffi`, 23 symbols, ABI 1.2.0) — the same runtime used by the Unity,
Godot, and WebAssembly adapters. **Zero business logic lives here** (ADR-088).

## Contents

- `MusterBox.uplugin` — plugin descriptor (Runtime + Editor modules)
- `Source/` — Runtime module (`MusterBox`) and Editor module (`MusterBoxEditor`)
- `ThirdParty/MusterBoxSDK/` — the C ABI header + platform lib folders
- `Docs/` — `INSTALL.md`, `QUICKSTART.md`, `BLUEPRINT_GUIDE.md`, `CPP_GUIDE.md`,
  `PLUGIN_GUIDE.md`, `API_REFERENCE.md`, `TROUBLESHOOTING.md` (canonical copies
  live in `docs/unreal/`)
- `Examples/` — pointer to `examples/unreal-basic/`
- `Tests/` — automation spec source

## Surface

`UMusterBoxSubsystem` (GameInstance subsystem + game-thread ticker):
Initialize, Start, Shutdown, Authenticate (async), RefreshSession (async),
Logout (async), PurchaseRequest/Verify/Report (async), GetSessionStatus,
SubmitEvent, PollEvents, GetStatus, GetDiagnostics, plus multicast delegates
for events, session, refresh, logout, status, errors, and purchases. All
Blueprint-exposed, including the `Async Authenticate`, `Async Refresh Session`,
`Async Purchase`, and `Async Logout` Blueprint nodes.

## Lifecycle

Initialize → Start → Authenticate → Running → SubmitEvent/PollEvents → Logout
→ Shutdown — identical to every other adapter.

## Docs

- `docs/unreal/ARCHITECTURE.md` — full design (layers, threading, memory)
- `docs/unreal/INSTALL.md` — installation
- `docs/unreal/QUICKSTART.md` — first lifecycle in 2 minutes
- `docs/unreal/BLUEPRINT_GUIDE.md` / `CPP_GUIDE.md` — API guides
- `docs/unreal/PURCHASES.md` — secure-PIN purchase flow
- `docs/unreal/PLUGIN_GUIDE.md` — building and packaging
- `docs/unreal/API_REFERENCE.md` / `TROUBLESHOOTING.md` — full API + triage
- `docs/decisions/ADR-088-unreal-engine-adapter-thin-boundary.md` — boundary

## Governance

- Boundary: ADR-081 (Layer 3), ADR-083 (network), ADR-088 (Unreal).
- Polling-only delivery: ADR-025.
- Version: in lockstep with SDK 1.0.0 / ABI 1.2.0.
