# Rust Headless Example

A plain Rust binary that exercises the complete MusterBox SDK lifecycle with no
game engine: configuration → initialize → start → authenticate → submit events →
drive the manual runtime → poll delivered events → graceful shutdown.

This is the fastest way to see the SDK end-to-end from the command line.

## Run

```bash
cargo run --manifest-path examples/rust-headless/Cargo.toml
```

Requires the Rust toolchain (rust-version 1.85.0+; edition 2024).

## What it demonstrates

| Step | API used |
|---|---|
| Validated config (schema 1) | `UnvalidatedConfig::new(...).validate(...)` |
| SDK creation | `MusterBoxSdk::initialize_with_authenticator` (offline mock backend) |
| Runtime start | `MusterBoxSdk::start` |
| Session auth | `MusterBoxSdk::authenticate(identifier, password)` |
| Event submission | `MusterBoxSdk::submit_event(type, payload)` |
| Manual tick + poll | `MusterBoxSdk::tick` + `MusterBoxSdk::poll_events` |
| Introspection | `MusterBoxSdk::status` / `MusterBoxSdk::diagnostics_json` |
| Shutdown | `MusterBoxSdk::shutdown(ShutdownMode::Graceful)` |

The example uses the testkit `MockAuthenticator` so it runs fully offline and
deterministically. In production, `MusterBoxSdk::initialize` + `authenticate`
talk to the real MusterBox backend (see `docs/integration/SESSION_SECURITY_GUIDE.md`).

## See also

- `examples/reference-game/` — a comprehensive 9-milestone empirical
  verification (crash recovery, backpressure, resume, runtime modes).
- `adapters/unity/Samples~` and `adapters/godot/demo/` — engine-embedded demos.
