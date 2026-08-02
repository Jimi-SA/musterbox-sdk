# ADR-033: Use of `reqwest` with `rustls` for HTTP Transport

**Status:** Accepted  
**Date:** 2026-07-30  
**Deciders:** SDK Architecture Team  
**Tags:** transport, http, tls, security

## Context

The SDK needs to make HTTP requests to the MusterBox control plane for operations like SDK bootstrap, session management, and health checks. We need an HTTP client that is:

- Cross-platform (Windows, macOS, Linux, consoles)
- Secure (no native TLS dependency chain)
- Async-capable (non-blocking for game engine integration)
- Lightweight (minimal dependency footprint)

## Decision

Use `reqwest` with the `rustls-tls` feature. Explicitly avoid the `native-tls` feature (which would link OpenSSL or SChannel).

### Rationale

1. **Cross-platform TLS**: `rustls` is a pure-Rust TLS implementation that works identically on all platforms. No OpenSSL, SChannel, or Secure Transport dependencies.
2. **No C dependency**: Avoids linking system libraries, which is critical for game engine plugins and consoles.
3. **Async by default**: `reqwest` uses `hyper` + `tokio`, providing a standard async HTTP stack.
4. **JSON support**: Built-in `json` feature provides `req.json(&value)` for serialization.
5. **Timeouts**: First-class support for connect and request timeouts.

### Rejected Alternatives

- **`ureq`**: Synchronous only; would block game engine main thread.
- **`attohttpc`**: Minimal but lacks TLS configuration and timeout controls.
- **`hyper` directly**: Too low-level; would require manual connection pooling and retry logic.
- **`curl` bindings**: C dependency, platform-specific, unsafe.

## Consequences

- `reqwest` + `rustls` adds ~40 dependencies to the lockfile (transitive).
- Async execution requires a tokio runtime; CLI commands create a temporary runtime.
- No dependency on OpenSSL, avoiding licensing and compatibility issues.
- The SDK remains fully Rust-native with no C dependencies.

## Related

- ADR-036: Strict separation of HTTP transport from WebSocket event plane
- ADR-035: Exponential backoff with jitter
