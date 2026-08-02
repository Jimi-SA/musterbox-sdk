# ADR-045: Credential Storage Delegation to Platform Impls

## Status

Accepted

## Date

2026-07-29

## Context

The MusterBox SDK needs credentials (short-lived access tokens per ADR-043)
to authenticate with the backend. The `CredentialProvider` trait (ADR-043)
abstracts _how_ tokens are obtained, but the SDK must also consider _where_
persistent credential state (if any) is stored.

Different platforms have different secure storage facilities:

- **Linux**: kernel keyring, secret-service (D-Bus), or encrypted files.
- **macOS**: Keychain Services (via `security` framework).
- **iOS**: Keychain Services.
- **Android**: Android Keystore / EncryptedSharedPreferences.
- **Windows**: Credential Manager / DPAPI.
- **Web**: localStorage (sessionStorage for session-scoped tokens).

The SDK should not dictate which storage mechanism is used. Instead, it should
delegate storage decisions to the platform-specific implementation, while
providing a consistent interface that the SDK's credential-using code paths
can depend on.

A secondary concern is **credential portability** — if the application wishes
to share credentials between the SDK and other components (e.g., an HTTP
client for REST API calls), the storage mechanism should be accessible to both.

## Decision

Credential storage is **entirely delegated to platform implementations**. The
SDK defines a `CredentialStorage` trait that platform integrators implement.
The SDK itself provides no built-in persistent credential storage.

### CredentialStorage Trait

```rust
/// Platform-specific secure storage for credential material.
///
/// The SDK uses this trait to read credentials that were stored by
/// the platform layer or the application. The trait deliberately
/// has no `store` or `write` methods — the SDK only reads credentials.
/// Writing credentials is the responsibility of the platform or
/// application auth layer.
#[async_trait]
pub trait CredentialStorage: Send + Sync {
    /// Read an access token from secure storage.
    ///
    /// Returns `None` if no token is stored or if the stored token
    /// cannot be decrypted.
    async fn read_access_token(&self) -> Result<Option<AccessToken>, StorageError>;

    /// Read a refresh token from secure storage (if applicable).
    ///
    /// Many platforms use refresh tokens to obtain new access tokens.
    /// The SDK does not use refresh tokens directly, but the platform
    /// implementation may need them for its own token refresh logic.
    async fn read_refresh_token(&self) -> Result<Option<RefreshToken>, StorageError>;
}
```

### Why Read-Only from the SDK's Perspective

The SDK's responsibility is _consuming_ credentials to authenticate WebSocket
connections. Writing credentials is the responsibility of:

1. **The platform authentication layer** (e.g., a login screen that obtains
   OAuth tokens and stores them in the platform keychain).
2. **The application's auth logic** (e.g., a background token refresh service).

By keeping the SDK's storage interface read-only, we avoid:
- The SDK needing to understand platform-specific write semantics.
- The SDK accidentally overwriting credentials that the platform manages.
- Tight coupling between the SDK's credential lifecycle and the platform's.

### Platform Implementation Examples

```rust
// macOS/iOS Keychain implementation
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub struct KeychainStorage {
    service_name: String,
    access_group: Option<String>,
}

#[async_trait]
impl CredentialStorage for KeychainStorage {
    async fn read_access_token(&self) -> Result<Option<AccessToken>, StorageError> {
        // Use security framework to read from Keychain.
        let data = Keychain::get(KeychainQuery {
            service: &self.service_name,
            account: "musterbox_access_token",
            ..Default::default()
        })?;
        Ok(data.and_then(|d| serde_json::from_slice(&d).ok()))
    }

    async fn read_refresh_token(&self) -> Result<Option<RefreshToken>, StorageError> {
        // Similar, with different account name.
        todo!()
    }
}

// Linux secret-service implementation
#[cfg(target_os = "linux")]
pub struct SecretServiceStorage {
    collection: String,
    label: String,
}

#[async_trait]
impl CredentialStorage for SecretServiceStorage {
    async fn read_access_token(&self) -> Result<Option<AccessToken>, StorageError> {
        // Use secret-service (D-Bus) to retrieve the secret.
        todo!()
    }

    async fn read_refresh_token(&self) -> Result<Option<RefreshToken>, StorageError> {
        todo!()
    }
}
```

### Integration with CredentialProvider

The `CredentialProvider` trait (ADR-043) receives a `CredentialStorage`
implementation at construction time:

```rust
pub struct OAuthCredentialProvider {
    storage: Arc<dyn CredentialStorage>,
    client_id: String,
    auth_url: String,
}

#[async_trait]
impl CredentialProvider for OAuthCredentialProvider {
    async fn get_token(&self) -> Result<AccessToken, CredentialError> {
        // First try reading from secure storage.
        if let Some(token) = self.storage.read_access_token().await? {
            if token.expires_at > Utc::now() + Duration::from_secs(30) {
                return Ok(token);
            }
        }

        // Token is missing or expired — need to refresh.
        // The provider uses its own logic (OAuth refresh, etc.)
        // and writes the new token to storage via platform code.
        self.refresh_token().await
    }
}
```

### What the SDK Ships

The SDK ships:
1. The `CredentialStorage` trait.
2. A **null implementation** (`NullStorage`) that always returns `None` for
   platforms where no secure storage is available (e.g., early development).
3. Documentation on how to implement the trait for each platform.
4. Reference implementations for macOS/iOS Keychain and Linux secret-service
   as optional Cargo features (behind `platform-keychain` and
   `platform-secret-service` features).

## Consequences

### Positive

- **Platform-appropriate security**: Each platform uses its native secure
  storage. No cross-platform abstraction layer that weakens security.
- **SDK simplicity**: The SDK has no credential write paths and no
  platform-specific storage code outside of optional feature-gated
  implementations.
- **Separation of concerns**: The SDK consumes credentials. The platform
  manages credentials. The application decides how credentials are obtained.
- **Portability**: Applications can share stored credentials between the SDK
  and other components (HTTP clients, etc.) since both use the same platform
  storage.
- **Testability**: `NullStorage` and mock implementations enable deterministic
  testing without platform-specific setup.

### Negative

- **Platform implementation burden**: Each platform integrator must implement
  `CredentialStorage`. For platforms without a reference implementation, this
  requires understanding the platform's secure storage APIs.
- **Read-only limitation**: If the SDK had write access, it could
  proactively cache refreshed tokens. With the read-only interface, the
  platform must have already stored the token before the SDK can use it.
- **Feature-gated implementations**: Shipping reference implementations as
  optional features adds Cargo feature complexity.
- **No cross-platform credential sharing**: If the application wants to move
  credentials across platforms (e.g., device migration), the platform-specific
  storage mechanisms are incompatible.

### Risks

- **Platform storage unavailability**: If secure storage is locked (e.g.,
  keychain locked on macOS), `read_access_token()` returns an error. The SDK
  must handle this gracefully. Mitigation: treat storage errors as "no token
  available" and let the credential provider obtain a fresh token through
  interactive auth.
- **Stale token in storage**: The platform may store a token that the server
  has revoked. Mitigation: the token refresh logic in the provider checks
  expiry and validity before returning the token.
