# Storage Trust Model

## Core Principle

**Local persistence is not backend acceptance.**

The storage layer persists events locally for crash recovery, audit logging,
and transport retry. It does not establish trust, verify authenticity, or
guarantee that stored data will be accepted by any recipient or backend.

## Trust Boundaries

```
┌─────────────────────────────────────────────────────┐
│                    DEVICE                            │
│                                                      │
│  ┌──────────────┐     ┌──────────────────────────┐  │
│  │  Application  │────▶│     Event Journal         │  │
│  │  Code         │     │  (local SQLite file)      │  │
│  └──────────────┘     └────────────┬─────────────┘  │
│                                    │                 │
│         trust boundary             │                 │
│                                    │                 │
└────────────────────────────────────┼─────────────────┘
                                     │
                         ╔═══════════╧═══════════╗
                         ║   UNTRUSTED ZONE       ║
                         ║   Network              ║
                         ║   Recipient            ║
                         ║   Backend Services     ║
                         ╚═══════════════════════╝
```

### What the Device Controls

- Event append order and timing
- Event state transitions
- Local file permissions
- Schema migrations
- Retention and compaction

### What the Device Does NOT Control

- Whether a backend accepts the event
- Whether a recipient trusts the event content
- Network transport integrity (handled separately)
- End-to-end encryption (handled by envelope layer)

## Stored Data Is Untrusted

All data read from the journal is treated as potentially tampered with. The
journal provides storage, not attestation.

```
  Read event from journal
         │
         ▼
  ┌──────────────────┐
  │ Recompute         │
  │ fingerprint from  │
  │ envelope bytes    │
  └────────┬─────────┘
           │
           ├── match ──▶ proceed with event
           │
           └── mismatch ▶ MBX-STORAGE-008
                         reject record
                         mark as corrupt
```

### Implications

1. **No implicit trust**: A stored event is not evidence of origin.
2. **No implicit authorization**: Storing an event does not authorize
   any backend action.
3. **No implicit delivery guarantee**: An event sitting in PENDING state
   may never be delivered.
4. **No implicit ordering guarantee**: Appended order does not imply
   delivery order.

## Fingerprints Are Not Signatures

The fingerprint stored with each event is a **data integrity check**, not a
cryptographic signature.

| Property          | Fingerprint        | Signature            |
|-------------------|--------------------|----------------------|
| Purpose           | Detect corruption  | Prove origin         |
| Verifiable by     | Anyone with data   | Recipient with pubkey|
| Tamper detection  | Yes                | Yes                  |
| Origin proof      | No                 | Yes                  |
| Non-repudiation   | No                 | Yes                  |
| Key material      | None               | Public/private keys  |

```
  Fingerprint = SHA-256(canonical_envelope_bytes)
```

A fingerprint tells you: "this data has not been modified since it was
written." It does not tell you: "this data was created by a trusted party."

## Device Owner Can Modify Storage

The device owner (or any process with filesystem access) can:

- Read all event data including envelope bytes
- Modify or delete event records
- Alter the database schema
- Delete the entire database file
- Forge fingerprints for modified data
- Replay events from the journal

This is by design. The storage layer is a **local persistence mechanism**,
not a security boundary.

### Mitigations

- **Envelope-level encryption**: Protects content at the application layer
  independent of storage.
- **End-to-end signatures**: Verify origin at the recipient, not at storage.
- **Backend revalidation**: Recipients revalidate all events on receipt
  (see ADR-032).
- **Tamper detection**: Fingerprint checks catch accidental corruption,
  not deliberate modification by the device owner.

## No Permanent Secrets

The event journal never stores:

- Encryption keys or key material
- Authentication tokens or credentials
- Private keys or signing material
- Session secrets
- API keys

```
┌─────────────────────────────────────────────────────┐
│              WHAT IS STORED                          │
├─────────────────────────────────────────────────────┤
│  Canonical envelope bytes (opaque to storage)       │
│  Event metadata (kind, timestamps, conversation)    │
│  Integrity fingerprint (SHA-256)                    │
│  State machine transitions                          │
│  Retry counters                                     │
└─────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────┐
│           WHAT IS NEVER STORED                      │
├─────────────────────────────────────────────────────┤
│  Encryption keys                                    │
│  Signing keys                                       │
│  Authentication tokens                              │
│  Passwords                                          │
│  Session secrets                                    │
│  API keys                                           │
│  PII beyond envelope metadata                       │
└─────────────────────────────────────────────────────┘
```

If envelope-level encryption is used, the encrypted bytes are stored as
opaque data. The storage layer cannot decrypt them and does not need to.

## Threat Model Summary

| Threat                           | Mitigation                         | Layer            |
|----------------------------------|-------------------------------------|------------------|
| Accidental data corruption       | Fingerprint verification            | Storage          |
| Disk failure                     | SQLite WAL + backup                 | Infrastructure   |
| Device compromise                | No secrets in journal               | Design           |
| Tampered stored events           | Revalidation on read                | Application      |
| Replay attacks                   | Nonces in envelope                  | Envelope         |
| Unauthorized event creation      | End-to-end signatures               | Application      |
| Man-in-the-middle                | TLS + envelope encryption           | Transport        |
| Backend impersonation            | Backend authentication              | Transport        |

## Security Properties

### Provided

- Tamper detection (fingerprint checks)
- Crash-safe persistence (SQLite ACID)
- Bounded storage (retention policies)
- Audit trail (state transition log)

### NOT Provided

- Confidentiality at rest (no storage encryption)
- Authentication of origin (fingerprints ≠ signatures)
- Tamper resistance (device owner has full access)
- Delivery guarantees (storage ≠ queue)
- Backend trust (local persistence ≠ acceptance)
