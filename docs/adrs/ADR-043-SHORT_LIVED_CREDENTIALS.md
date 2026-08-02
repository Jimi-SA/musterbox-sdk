# ADR-043: Short-Lived Credentials Only — No Permanent Secrets

## Status

Accepted

## Date

2026-07-29

## Context

The MusterBox SDK needs to authenticate with the backend over WebSocket.
Authentication credentials must be available to the SDK at runtime, but how
they are obtained and how long they live has security implications:

- **Long-lived API keys**: A static key embedded in the application binary or
  configuration. If leaked, the key is valid indefinitely until revoked.
- **Long-lived refresh tokens**: A token stored on device that can be exchanged
  for short-lived access tokens. If leaked, the attacker can mint access tokens
  until the refresh token is revoked.
- **Short-lived access tokens**: A token valid for minutes to hours, obtained
  from an auth server. The window of exposure if leaked is bounded.
- **Device identity keys**: A long-lived key baked into the device (e.g., at
  manufacturing time) used only to authenticate to the auth server, not to the
  data plane.

The SDK must choose a credential model that balances security, usability, and
complexity.

## Decision

The SDK never stores or handles long-lived secrets. All credentials used by the
SDK are **short-lived access tokens** with a maximum lifetime of 1 hour. The
SDK obtains these tokens from a credential provider abstraction at connect time
and refreshes them before expiry.

### Credential Model

```
┌──────────────┐     ┌──────────────────┐     ┌──────────────┐
│  Application  │     │  MusterBox SDK    │     │   Backend    │
│  (or Auth     │     │                   │     │              │
│   Provider)   │     │                   │     │              │
│              │     │                   │     │              │
│  Obtain token │────>│  Store in memory  │────>│  Authenticate│
│  (OAuth,      │     │  Token has TTL    │     │  Validate   │
│  OIDC, etc.)  │     │  Max 1 hour       │     │  signature  │
└──────────────┘     └──────────────────┘     └──────────────┘
```

### Credential Provider Trait

```rust
#[async_trait]
pub trait CredentialProvider: Send + Sync {
    /// Returns a valid access token. May block to refresh if needed.
    async fn get_token(&self) -> Result<AccessToken, CredentialError>;

    /// Called by the SDK when the token is rejected by the server.
    /// The provider should invalidate its cache and fetch a new token.
    async fn on_rejected(&self) -> Result<AccessToken, CredentialError>;
}

#[derive(Debug, Clone)]
pub struct AccessToken {
    /// The token value (JWT, opaque string, etc.).
    pub value: String,
    /// When this token expires.
    pub expires_at: DateTime<Utc>,
    /// The token type (Bearer, etc.).
    pub token_type: String,
}
```

### What the SDK Does NOT Do

1. **No storage of refresh tokens**: The SDK does not persist refresh tokens.
   The credential provider may do so externally, but the SDK has no knowledge
   of them.
2. **No storage of API keys**: The SDK never sees long-lived API keys. The
   credential provider abstracts them away.
3. **No offline authentication**: If no valid access token is available, the
   SDK does not attempt to connect. It reports an error to the application.
4. **No token generation**: The SDK does not mint tokens. It only consumes
   tokens from the provider.

### Token Lifecycle

```
                    ┌──────────────┐
                    │  No Token     │
                    └──────┬───────┘
                           │ connect requested
                           v
                    ┌──────────────┐
              ┌────>│  Request      │
              │     │  Token        │
              │     └──────┬───────┘
              │            │ provider.get_token()
              │            v
              │     ┌──────────────┐
              │     │  Token       │
              │     │  Acquired    │
              │     └──────┬───────┘
              │            │ use for WebSocket connect
              │            v
              │     ┌──────────────┐
              │     │  Connected   │
              │     └──────┬───────┘
              │            │ token expires? or server rejects?
              │            v
              │     ┌──────────────┐
              │     │  Token       │
              │     │  Stale/      │
              │     │  Rejected    │
              │     └──────┬───────┘
              │            │
              └────────────┘
```

### Token Expiry Check

Before initiating a WebSocket connection, the SDK checks:

```rust
pub fn is_token_valid(token: &AccessToken, skew: Duration) -> bool {
    let now = Utc::now();
    // Apply 30-second clock skew buffer.
    token.expires_at > now + skew
}
```

If the token is expired or expires within the skew buffer, the SDK calls
`provider.get_token()` to obtain a fresh one before connecting.

## Consequences

### Positive

- **Bounded exposure**: A leaked token is valid for at most 1 hour.
  Compromise of the device leaks ephemeral credentials, not permanent secrets.
- **No secret management in SDK**: The SDK delegates all credential lifecycle
  to the provider. The SDK itself has no secret storage, rotation, or
  revocation logic.
- **Provider flexibility**: Applications can use OAuth, OIDC, custom auth,
  or even platform-specific authentication (Apple Sign-In, Google Play
  Services) behind the `CredentialProvider` trait.
- **Simplified compliance**: The SDK does not store sensitive authentication
  material. This reduces the scope of audits and compliance requirements.

### Negative

- **Online dependency**: The SDK cannot connect without a valid token, which
  requires the credential provider to be functional. If the auth server is
  unreachable, the SDK cannot connect even if the backend is available.
- **Token refresh overhead**: The credential provider must refresh tokens
  proactively. If refresh fails at connect time, the user experiences a
  connection failure.
- **Provider contract complexity**: The `on_rejected()` callback adds
  complexity. The provider must handle the case where the server rejects a
  token, potentially because of clock skew, revocation, or provider bugs.
- **No offline queueing**: If the SDK cannot obtain a token, it cannot
  enqueue messages for later delivery (since the token might be needed to
  establish trust). Mitigation: the application can queue messages locally
  before calling the SDK, but this is outside the SDK's scope.

### Risks

- **Clock skew**: If the device clock is significantly wrong, the SDK may
  reject valid tokens (clock ahead) or use expired tokens (clock behind).
  Mitigation: the skew buffer (30 seconds) accounts for minor drift, and the
  server enforces its own clock validation.
- **Provider blocks on token fetch**: If the credential provider performs
  synchronous I/O (e.g., HTTP request to auth server) in `get_token()`, it
  blocks the async runtime. Mitigation: the provider is documented as async
  and should use non-blocking I/O.
