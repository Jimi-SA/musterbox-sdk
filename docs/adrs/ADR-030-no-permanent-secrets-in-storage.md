# ADR-030: No Permanent Secrets in Storage

## Status

Accepted

## Date

2026-07-28

## Context

The MusterBox SDK event journal persists messages and metadata to local storage.
A natural question arises: should the journal also store authentication
credentials, encryption keys, or session tokens needed for backend communication?

Considerations:

- **Convenience**: Storing tokens locally avoids re-authentication on restart.
- **Device compromise**: If the device is stolen or the storage file is
  extracted, any secrets in the journal are exposed.
- **Platform security**: Modern operating systems provide secure storage
  (Keychain, Keystore, TPM) designed for secrets. The event journal is not
  such a store.
- **Scope creep**: Adding secret management to the journal increases its
  attack surface and complexity.
- **Audit implications**: Storing credentials alongside message content
  violates the principle of least privilege.

## Decision

The event journal never stores:

- Authentication tokens (OAuth, JWT, API keys)
- Encryption keys (symmetric or asymmetric)
- Signing keys or key material
- Session secrets or cookies
- Passwords or password hashes
- TLS certificates or private keys
- Device attestation material

The journal stores only:

- Canonical envelope bytes (opaque to storage)
- Event metadata (kind, timestamps, conversation ID, retry state)
- Integrity fingerprint (SHA-256 of envelope bytes)
- State transition log

### Enforcement

1. **No secret fields in AppendRequest**: The append API does not accept
   a secrets parameter.
2. **No secret parsing**: The storage layer never inspects envelope bytes.
   Secrets encrypted at the envelope layer remain opaque.
3. **Code review gate**: Any PR that adds credential-related fields to
   storage types is blocked.
4. **CI lint**: A custom lint checks that no storage types contain fields
   named `key`, `token`, `secret`, `credential`, `password`, or similar.

### Secret Storage Separation

Applications requiring local secret storage should use:

- **Linux**: kernel keyring, systemd-creds, or TPM-backed storage
- **macOS**: Keychain Services
- **Windows**: Windows Credential Manager or DPAPI
- **Cross-platform**: Platform-agnostic HSM libraries (e.g., `secrecy` crate)

```
┌─────────────────────────────────────────────────┐
│              Secret Storage Separation            │
│                                                   │
│  ┌────────────────┐  ┌────────────────────────┐  │
│  │  Event Journal  │  │  Platform Secure Store  │ │
│  │                 │  │                         │ │
│  │  • Messages     │  │  • Auth tokens          │ │
│  │  • Metadata     │  │  • Encryption keys      │ │
│  │  • Fingerprints │  │  • Session secrets      │ │
│  │  • State logs   │  │  • Certificates         │ │
│  │                 │  │                         │ │
│  │  File:          │  │  Managed by:            │ │
│  │  events.db      │  │  OS / HSM / TPM         │ │
│  └────────────────┘  └────────────────────────┘  │
│                                                   │
│  No cross-references. No shared storage.          │
└─────────────────────────────────────────────────┘
```

## Consequences

### Positive

- **Reduced attack surface**: Stealing the database file exposes messages
  but not credentials. An attacker cannot use the journal to authenticate
  to backends.
- **Clear responsibility boundary**: The storage layer is a persistence
  mechanism, not a security boundary. Secret management is delegated to
  purpose-built platform facilities.
- **Simpler compliance**: Not storing credentials simplifies security audits
  and reduces scope for PCI-DSS, SOC 2, and similar frameworks.
- **Defense in depth**: Even if the journal is compromised, the attacker
  lacks the credentials needed to impersonate the device.
- **Forward compatibility**: As backend authentication evolves (e.g., moving
  from tokens to mTLS), the journal is unaffected.

### Negative

- **Re-authentication overhead**: Without stored tokens, the application must
  re-authenticate on every startup. Mitigation: platform secure storage
  caches tokens outside the journal.
- **Two storage systems**: Applications must manage both the journal and the
  secure store. This adds complexity to the integration layer.
- **Platform dependency**: Secure storage APIs differ across platforms.
  Mitigation: use a cross-platform abstraction library.

### Risks

- **Envelope layer may store secrets**: If envelope encryption keys are
  stored in envelope metadata, the journal indirectly stores key material.
  Mitigation: envelope encryption keys must also use platform secure storage.
  This is enforced by the envelope layer's own security policy, not the
  storage layer.
