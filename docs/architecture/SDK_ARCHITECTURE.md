# SDK Architecture

## Layer diagram

```
┌─────────────────────────────────────────────┐
│             Game Client Code                 │
├─────────────────────────────────────────────┤
│              musterbox-sdk                   │
│  (MusterBoxSdk, SdkError, SdkStatus, ...)   │
├──────────┬──────────┬──────────┬────────────┤
│ config   │ runtime  │ storage  │ transport  │
├──────────┴──────────┴──────────┴────────────┤
│              musterbox-core                  │
│  (types, traits, shared primitives)         │
├─────────────────────────────────────────────┤
│              musterbox-protocol              │
│  (wire format, sequence, resume tokens)     │
└─────────────────────────────────────────────┘
```

## Crate responsibilities

| Crate | Role |
|---|---|
| `musterbox-sdk` | Public API facade. Re-exports, lifecycle, error types. |
| `musterbox-ffi` | C ABI boundary. Opaque handles, extern functions, panic containment. |
| `musterbox-config` | Configuration types, loading, validation. |
| `musterbox-runtime` | Tick loop, event scheduling, lifecycle coordination. |
| `musterbox-storage` | Durable event journal (SQLite), message persistence. |
| `musterbox-transport` | WebSocket transport, connection management, I/O. |
| `musterbox-protocol` | Wire protocol, message types, session negotiation. |
| `musterbox-core` | Shared primitives, traits, fundamental types. |
| `musterbox-testkit` | Test utilities, mock transport, hermetic test runtime. |

## Design principles

- **Single entry point**: All public API is accessed through `MusterBoxSdk`.
- **Validation boundary**: Config is validated before SDK construction; invalid states are unrepresentable.
- **Transactional operations**: Each SDK method is a self-contained transaction.
- **No unsafe in SDK**: All `unsafe` is confined to the FFI crate.
- **Async internally, sync externally**: The SDK presents a synchronous interface; async is managed inside.
