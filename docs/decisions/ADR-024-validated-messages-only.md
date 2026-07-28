# ADR-024: Validated Messages Only

## Status

Accepted

## Context

The MusterBox SDK runtime communicates with a game server over a network transport. Raw bytes arrive from the network in various formats (TCP streams, WebSocket frames, UDP datagrams) and must be parsed, validated, and deserialized before the runtime can act on them.

A tempting design is to have the runtime accept raw bytes and perform parsing internally. This creates several problems:

- The runtime becomes coupled to specific wire formats and serialization schemas.
- Invalid or malformed data can cause parsing failures deep inside the runtime, leading to panics or inconsistent state.
- Error handling for malformed data is distributed across the runtime rather than centralized in one place.
- Testing the runtime requires constructing valid wire bytes, which couples tests to the transport layer.

The runtime should only operate on messages it can validate. Raw wire data is the transport's responsibility.

## Decision

The runtime accepts **only validated protocol messages**. Raw wire data is the transport layer's responsibility.

### Validation Boundary

1. **Transport layer parses raw bytes.** The transport implementation (TCP, WebSocket, UDP) receives raw bytes, reassembles them into frames, and deserializes them into protocol messages.

2. **Transport layer validates messages.** Before passing messages to the runtime, the transport validates:
   - Message type is recognized.
   - Message fields are present and of the expected type.
   - Message size is within acceptable bounds.
   - Required fields (e.g., session ID, player ID) are valid.

3. **Runtime receives only valid messages.** The runtime's command queue accepts only `ValidatedCommand` and `ValidatedEvent` types. These types are constructed by the transport layer after validation succeeds.

4. **Invalid messages are rejected at the transport level.** If validation fails, the transport layer:
   - Logs the validation error with diagnostic information (raw bytes, error reason).
   - Reports the error to the adapter via `adapter.on_validation_error()`.
   - Discards the invalid message.
   - Does **not** pass it to the runtime.

### Message Types

The runtime works with these validated types:

- `ValidatedCommand`: A command from the engine to the runtime (e.g., "send chat message", "update player state").
- `ValidatedEvent`: An event from the server to the runtime (e.g., "player joined", "state update received").
- `ValidatedResponse`: A response to a previously sent command (e.g., "chat message sent successfully").

Each type is a strongly-typed struct with all fields validated and deserialized. No raw bytes or unparsed strings are exposed at the runtime level.

### Schema Versioning

Messages include a schema version field. The runtime validates that the message version is compatible with the version it expects. Incompatible versions are rejected with `MBX-RUNTIME-018` (schema version mismatch).

### Testing Boundary

The SDK provides message builders for testing:

```rust
let event = ValidatedEvent::player_joined(PlayerId::new(1), "Alice".into());
```

Tests construct validated messages directly, bypassing the transport layer entirely. This decouples runtime tests from wire format details.

## Consequences

**Positive:**

- The runtime is decoupled from wire format specifics. Changing the wire format (e.g., switching from JSON to Protobuf) only affects the transport layer.
- All message validation is centralized in the transport layer, making it easier to audit and test.
- The runtime never encounters malformed data, eliminating a class of panics and error-handling complexity.
- Testing is simplified: tests use validated message builders, not raw bytes.

**Negative:**

- The transport layer bears the full burden of parsing and validation. Complex schemas may require significant validation code.
- There is a parsing/serialization overhead for every message. This is unavoidable for any type-safe system.
- Schema version mismatches between client and server may cause silent message rejection if not properly logged.

**Mitigations:**

- The SDK provides a schema definition language and code generator for validated message types, reducing the manual effort of writing parsers.
- The transport layer is pluggable: users can provide their own transport implementation that parses their preferred wire format and converts to the SDK's validated types.
- Schema version mismatches are logged at `WARN` level and reported to the adapter, ensuring they are not silently ignored.
