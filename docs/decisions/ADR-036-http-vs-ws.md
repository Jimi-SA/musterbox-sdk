# ADR-036: Strict Separation of HTTP Transport from WebSocket Event Plane

**Status:** Accepted  
**Date:** 2026-07-30  
**Deciders:** SDK Architecture Team  
**Tags:** transport, websocket, architecture, isolation

## Context

The SDK has two distinct networking needs:

1. **Control plane (HTTP)**: Low-frequency, high-reliability operations — bootstrap, configuration, authentication, session management, health checks.
2. **Event plane (WebSocket)**: High-frequency, low-latency streaming — real-time events, gameplay observations, state synchronization.

These have different reliability, latency, and security characteristics. Mixing them in a single transport implementation would create unnecessary coupling and complexity.

## Decision

Maintain strict separation between HTTP and WebSocket transport.

### Control Plane: `musterbox-transport` (HTTP)

- Request/response semantics.
- Retry with exponential backoff.
- Idempotency key enforcement.
- Rate-limit header parsing.
- Strict timeouts per request.
- TLS via rustls.
- Correlation IDs for tracing.
- Safe logging with redaction.

### Event Plane: Future crate (NOT `musterbox-transport`)

- Bidirectional streaming.
- Reconnection with sequence-based recovery.
- Heartbeat/ping-pong.
- Message ordering guarantees.
- Backpressure handling.
- Will be implemented in a later prompt (Prompt 8+).

### Separation Rules

1. `musterbox-transport` MUST NOT import or reference any WebSocket crate (`tokio-tungstenite`, `tungstenite`, etc.).
2. The event plane crate MUST NOT import `musterbox-transport`.
3. Shared types (CorrelationId, error codes, retry policies) live in `musterbox-core` or are duplicated with clear documentation.
4. The CLI `transport` commands MUST NOT imply WebSocket functionality.
5. No shared connection pool between HTTP and WebSocket.

## Consequences

- Clean separation of concerns: HTTP client is simple, focused, and well-tested.
- Event-plane implementation can use different reliability strategies (reconnection, sequence recovery).
- Some code duplication for shared concepts (correlation IDs, error formatting).
- Future integration will happen at the `musterbox-client` facade level.

## Related

- ADR-033: Use of reqwest with rustls
- Future ADR: WebSocket event plane design
