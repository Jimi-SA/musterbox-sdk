# MusterBox Unreal — Troubleshooting

Quick triage guide for the **MusterBox** UE 5.3+ plugin (SDK 1.0.0, C ABI 1.2.0).

## Build / install

| Symptom | Cause | Fix |
|---|---|---|
| Build fails: `MusterBox SDK runtime not found for <platform>: .../libmusterbox_ffi...` | `ThirdParty/MusterBoxSDK/lib/<platform>/` has no matching library. `MusterBox.Build.cs` hard-requires it (no headers-only fallback). | Install the matching artifact from the release distribution (`dist/native/<triple>/`) or run `bash scripts/package-unreal.sh <version>`. See `INSTALL.md` §2. |
| Link errors referencing `musterbox_*` (Windows) | Import library `musterbox_ffi.lib` missing. | It is generated at package time; re-package, or build it manually (`llvm-readobj --coff-exports` → `.def` → `llvm-dlltool -m i386:x86-64 -d file.def -l file.lib`). |
| Module `MusterBox` fails to load: non-standard descriptor field | Plugin copied from an older snapshot. | Use the current `MusterBox.uplugin`; the `AllowUnrealPluginLoading` field was removed. |
| Editor says the runtime is unavailable | `musterbox_abi_version()` returned 0 — dylib not loadable (missing rpath / not next to the binary on macOS/iOS). | Confirm the shared library is staged next to the game binary; on macOS the dylib must be in `Mac/<arch>/` and resolvable at load time. |

## Runtime

| Symptom | Cause | Fix |
|---|---|---|
| `MusterBox ABI mismatch: adapter expects 00010200, runtime reports ...` | Runtime version ≠ plugin ABI. | Install the matching 1.2.0 runtime for every platform. |
| `Authenticate` fails with code 8 / session errors | Not authenticated or session invalid. | Bind `OnAuthenticated`/`OnError`; do not fabricate success — relay the error to the player. |
| `refresh` returns `false` | Nothing to refresh, or the token expired. | Re-run `Authenticate`. `{"refreshed":false}` is a normal outcome, not an error. |
| `Purchase Verify` returns `wrong_pin` / `locked` | PIN attempts exhausted. | Follow the SDK `attempts`/`locked` fields in the outcome JSON; never retry blindly. |
| `OnPurchaseResult` carries code 8 | Relay called without an authenticated session. | Authenticate first; the SDK rejects purchase relays until a valid session exists. |
| No events in `OnEventReceived` | SDK outbox empty, or `PollEvents`/ticker not running. | `IsTickable()` is false until `Initialize`; confirm lifecycle order (`Initialize` → `Start`). |
| `Initialize` fails in-editor | `ConfigJson` missing `schema_version` / `game.game_id`. | Pass a valid config; the SDK validates, the adapter only forwards the error via `OnError`. |

## Performance

| Symptom | Cause | Fix |
|---|---|---|
| First call feels slow | One-time runtime init + worker pool warm-up. | Expected; subsequent calls use pooled worker threads. |
| Event-heavy ticks | Each event is a JSON parse (SDK hands JSON only). | Batch with `PollEvents(MaxEvents)`; keep `MaxEvents` bounded. The default ticker drains the whole outbox per tick. |

## Security

| Question | Answer |
|---|---|
| Are tokens visible to Unreal? | No — `GetSessionStatus`/`GetSessionStatusJson` expose only `authenticated`, `has_valid_token`, `game_id`, `session_id` (ADR-082). |
| Does the adapter do networking? | No — no HTTP/WS client; `check-sdk-boundaries.sh` enforces it. All transport lives in the SDK. |
| Is anything sensitive logged? | No — config/credentials are never logged; purchase outcome JSON is logged only at `VeryVerbose`. |

## Diagnostics

- Run the automation tests:
  `YourProject.exe -ExecCmds="Automation RunTests MusterBox; Quit"` —
  `MusterBox.Runtime.*` specs pass against a real library and EarlyExit when
  absent.
- Open `Tools → MusterBox` in the editor for a live ABI/SDK version panel.
- If the game log shows nothing from `LogMusterBox`, confirm the plugin is
  enabled in the `.uproject` and the runtime module loaded (check
  `Plugin → MusterBox` in the editor's plugin manager).

## Still stuck?

Include in any bug report:

1. UE version + platform/arch.
2. The `LogMusterBox` lines from startup.
3. `MusterBox.GetDiagnosticsJson()` output.
4. The exact `FMusterBoxError` (code + message) from the failing call.
5. Whether the artifact in `ThirdParty/MusterBoxSDK/lib/<platform>/` was
   verified with `scripts/check-abi-symbols.sh`.
