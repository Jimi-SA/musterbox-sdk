# WebSocket Trust Model

## Overview

The MusterBox SDK WebSocket trust model defines the security boundaries and trust assumptions between the SDK client, the MusterBox backend, and the game engine integration. It follows the principle of least privilege and assumes a zero-trust network environment.

## Trust Boundaries

```
┌──────────────────┐     TLS 1.2/1.3      ┌──────────────────┐
│   SDK Client     │◀────────────────────▶│  MusterBox       │
│   (Game Server)  │    wss://            │  Backend         │
└──────────────────┘                      └──────────────────┘
        │                                        │
        │ Trusted                               │ Trusted
        │ (same process)                        │ (infrastructure)
        ▼                                        ▼
┌──────────────────┐                      ┌──────────────────┐
│ Game Engine      │                      │ Auth Service     │
│ (Main Thread)    │                      │ (Token Issuance) │
└──────────────────┘                      └──────────────────┘
```

## Trust Assumptions

### SDK Client (Game Server)

- The SDK runs within the game server process and shares its memory space.
- The game engine integration is trusted to correctly implement the adapter interface.
- The SDK does not validate the game engine's calls for malicious input beyond type checking.
- Session tokens and credentials stored in memory are accessible to the host process.

### MusterBox Backend

- The backend is trusted to validate all authentication and authorization.
- The backend is trusted to enforce rate limits and access controls.
- The backend is trusted to correctly implement the WebSocket protocol.
- TLS certificate validation uses webpki roots; no custom CA is required.

### Network

- The network between client and backend is **not trusted**.
- All communication occurs over TLS-encrypted WebSocket (`wss://`).
- The SDK does not support plain-text WebSocket (`ws://`) in production.
- Certificate pinning is not required; standard PKI trust is sufficient.

## What the SDK Does NOT Trust

- **Other clients**: No client can impersonate another; session tokens are cryptographically bound.
- **Network intermediaries**: TLS prevents tampering and eavesdropping.
- **Downgrade attacks**: The SDK negotiates the highest supported protocol version and rejects downgrade attempts.
- **Replay attacks**: Each message includes a nonce and timestamp for replay protection.

## Key Exchange

- TLS 1.2/1.3 session keys are negotiated via the WebSocket TLS handshake.
- Application-level encryption is not used; TLS provides channel encryption.
- Session tokens are transmitted only over the established TLS channel.

## Token Security

- Session tokens are generated server-side and transmitted over TLS.
- Tokens are short-lived (configurable, default 1 hour).
- Refresh tokens have longer lifetimes (configurable, default 24 hours).
- The SDK stores tokens in process memory only; never persisted to disk.

## Auditing

- All WebSocket connection events are logged with correlation IDs.
- Authentication failures are logged with reason codes.
- Token refresh and revocation events are logged.
- Logs do not contain session tokens or credentials.

## See Also

- [`CREDENTIAL_SECURITY.md`](./CREDENTIAL_SECURITY.md)
- [`REDACTION_POLICY.md`](./REDACTION_POLICY.md)
- [`../integration/WEBSOCKET_API_GUIDE.md`](../integration/WEBSOCKET_API_GUIDE.md)
