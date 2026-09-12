# Integration Documentation

This directory contains integration documentation for the MusterBox SDK: the
Rust API, C ABI, CLI, engine adapters, and their underlying subsystems.

## Start Here

- `QUICKSTART.md` — five-minute setup for Rust, C, Godot, and Unity
- `SDK_LIFECYCLE.md` — the SDK object lifecycle (initialize → start → shutdown)

## Public Surfaces

- `C_API_REFERENCE.md` — the stable C ABI (`musterbox-ffi`), types, and the
  generated `include/musterbox_ffi.h` header
- `CLI_COMMANDS.md` — full command reference for `musterbox`
- `CLI_GUIDE.md` — workflow-oriented CLI guide (init, login, build, package)
- `QUICKSTART.md` — per-engine quickstarts

## Subsystem Guides

- `RUNTIME_API_GUIDE.md` — `musterbox-runtime`: runtime modes, tick budget,
  queue and worker supervision
- `TRANSPORT_API_GUIDE.md` — `musterbox-transport`: control-plane client,
  endpoint resolution, idempotency
- `WEBSOCKET_API_GUIDE.md` — `musterbox-event-plane`: real-time event plane,
  wallet stream, heartbeats, reconnect
- `STORAGE_API_GUIDE.md` — `musterbox-storage`: durable event journal,
  claiming, retention, compaction
- `SESSION_SECURITY_GUIDE.md` — `musterbox-session`: authentication, tokens,
  refresh, redaction
- `OUTBOUND_PIPELINE_GUIDE.md` — `musterbox-client`: outbound pipeline,
  batching, flushing, drain
- `PURCHASE_FLOW_GUIDE.md` — secure MPC-backed purchase flow (preflight → PIN
  session → backend verify)
- `TRANSPORT_SECURITY.md` — TLS, trust, and transport security properties
- `OBSERVABILITY_GUIDE.md` — diagnostics, health checks, structured logging

## Error Codes

- `PIPELINE_ERROR_CODES.md`, `RUNTIME_ERROR_CODES.md`, `SESSION_ERROR_CODES.md`,
  `STORAGE_ERROR_CODES.md`, `TRANSPORT_ERROR_CODES.md`, `WEBSOCKET_ERROR_CODES.md`

## Tooling & Diagnostics

- `DOCTOR_COMMAND.md` — `musterbox doctor`
- `DIAGNOSTIC_BUNDLES.md` — `musterbox diagnostics generate`
- `CONTRACT_TESTS.md`, `TESTKIT_GUIDE.md`, `FIXTURE_GENERATION.md`,
  `FAILURE_SIMULATION.md`

See `docs/architecture/PROTOCOL_INDEPENDENCE_RULES.md` for the protocol
independence requirements enforced across all transports.
