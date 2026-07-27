# ADR-016: Protocol Message Registry

## Status
Accepted

## Context
The protocol defines multiple message kinds across command, event, and response categories. Clients and servers need a way to:
- Enumerate all known message kinds
- Validate that a message kind is recognized
- Retrieve metadata about a message kind (required fields, payload limits)
- Generate documentation from the registry

## Decision
- The `MessageRegistry` stores `MessageRegistration` entries keyed by kind string
- `build_default_registry()` returns a pre-populated registry with 27 message kinds:
  - 7 command kinds: `sdk.initialize`, `session.open`, `session.close`, `event.submit`, `flush`, `health.check`, `compatibility.check`
  - 20 event kinds: gameplay, SDK lifecycle, session, and buffer events
  - 7 response kinds: `*.accepted`, `health.check.ok`, `compatibility.check.result`
- Each registration includes: kind, category, description, required fields, optional fields, requires_response flag, max_payload_size
- The registry is `Clone + Serialize + Deserialize` for embedding in configs and tests
- Maximum registered kinds: 256 (compile-time constant)

## Consequences
- New message kinds can be added without breaking existing code
- The registry serves as a single source of truth for message metadata
- Schema generation tools can consume the registry
- Test fixtures can validate against the registry
- The registry is immutable after construction (no runtime mutation after `build_default_registry`)
