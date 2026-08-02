# ADR-056: Unity Lifecycle Integration

## Status

Accepted

## Context

The Unity SDK must handle Unity-specific lifecycle events: domain reload, play mode changes, pause/resume, and application quit. Failure to handle these can cause crashes or resource leaks.

## Decision

### Domain reload

The `MusterBoxSdk` MonoBehaviour:
- Uses `DontDestroyOnLoad` to survive scene loads.
- Handles domain reload via `OnDestroy`: if the SDK is running, it performs an immediate shutdown.
- The singleton pattern ensures only one instance exists after reload.

### Play mode

- `Awake` sets up the singleton and marks for persistence.
- `Start` is not used for SDK initialization (user calls `Initialize` explicitly).
- `OnDestroy` performs forced shutdown if user did not call `Shutdown`.

### Pause/Resume

- `OnApplicationPause` logs pause/resume events.
- The SDK handles transport disconnection/reconnection internally.

### Application quit

- `OnApplicationQuit` calls `Shutdown(Graceful)` to flush events.
- If `Shutdown` was already called, `OnApplicationQuit` is a no-op.

### Error handling

- All native calls check return codes.
- Errors are logged via `Debug.LogError` and dispatched through `OnError`.
- The SDK is left in a stable state after errors.

## Consequences

- No resource leaks from forgotten shutdown.
- Safe domain reload without crashes.
- Events are flushed on graceful shutdown.
- Users do not need to manage lifecycle manually beyond calling `Initialize`.

## Alternatives Considered

- **Manual lifecycle**: Requires users to call shutdown everywhere; error-prone.
- **Finalizer-based cleanup**: Non-deterministic; Mono's GC may not run in time.
- **Editor app domain reload**: Handled by OnDestroy; no special editor code needed.
