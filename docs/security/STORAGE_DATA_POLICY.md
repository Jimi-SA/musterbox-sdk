# Storage Data Policy

## Overview

This document defines exactly what data is stored in the event journal, what is
never stored, and the rationale for each decision. The storage layer follows a
principle of minimal data retention.

## What Is Stored

### Canonical Envelope Bytes

The raw bytes of the message envelope as produced by the envelope layer. The
storage layer treats these as an **opaque blob** — it never parses, decrypts,
or interprets the contents.

```
┌─────────────────────────────────────────────────┐
│              Envelope Bytes (blob)               │
├─────────────────────────────────────────────────┤
│  • Serialized message content                   │
│  • May be encrypted (opaque to storage)         │
│  • Variable length                              │
│  • Stored exactly as provided by caller         │
│  • Never mutated after append                   │
└─────────────────────────────────────────────────┘
```

**Rationale**: Storage is a persistence mechanism, not a processing layer.
Treating envelope bytes as opaque preserves the separation of concerns and
allows encryption to be added at the envelope layer without storage changes.

### Event Metadata

Structured metadata associated with each event record:

```
┌─────────────────────────────────────────────────┐
│              Metadata Fields                     │
├─────────────────────────────────────────────────┤
│  message_id:    TEXT (unique)                   │
│    Client-supplied message identifier           │
│                                                 │
│  session_id:    Option<TEXT>                    │
│    Session the event belongs to                 │
│                                                 │
│  game_id:       Option<TEXT>                    │
│    Game the event belongs to                    │
│                                                 │
│  sequence_number / sequence_scope:              │
│    Per-scope delivery ordering                  │
│                                                 │
│  created_at / persisted_at:  INTEGER (ms)       │
│    When the event was created / persisted       │
│                                                 │
│  attempt_count:  INTEGER                        │
│    Number of delivery attempts                  │
│                                                 │
│  last_attempt_at / next_attempt_at:             │
│    INTEGER (ms)                                 │
│                                                 │
│  state:         pending/claimed/acknowledged/   │
│                 rejected/dead_letter/discarded  │
│                                                 │
│  lease_owner / lease_expires_at:                │
│    Current claim lease, if claimed              │
│                                                 │
│  last_error_code / last_error_message:          │
│    Last failure detail, if any                  │
│                                                 │
│  content_fingerprint / envelope_fingerprint:    │
│    Integrity verification hashes                │
└─────────────────────────────────────────────────┘
```

**Rationale**: Minimal metadata enables state machine operation and
recovery without revealing message content to the storage layer.

### Integrity Fingerprint

A SHA-256 hash computed over the canonical envelope bytes:

```
fingerprint = SHA-256(canonical_envelope_bytes)
```

```
┌─────────────────────────────────────────────────┐
│           Fingerprint Properties                 │
├─────────────────────────────────────────────────┤
│  • 32 bytes (256 bits)                          │
│  • Stored alongside each event record           │
│  • Verified on every read                       │
│  • Used for corruption detection                │
│  • NOT a cryptographic signature                │
│  • NOT tied to any key material                 │
└─────────────────────────────────────────────────┘
```

**Rationale**: Detect accidental corruption (bit rot, partial writes) without
the overhead of cryptographic signatures. Signatures are the responsibility
of the envelope/application layer.

### Event ID

A monotonically increasing integer assigned at append time:

```
┌─────────────────────────────────────────────────┐
│           EventId Properties                     │
├─────────────────────────────────────────────────┤
│  • u64 integer                                  │
│  • Monotonically increasing within a journal    │
│  • Primary key in the database                  │
│  • Never reused, even after deletion            │
│  • Used for claim/acknowledge operations        │
└─────────────────────────────────────────────────┘
```

**Rationale**: Simple, efficient primary key that preserves append order
without requiring external coordination.

### State and Transitions

The current lifecycle state and a log of transitions:

```
┌─────────────────────────────────────────────────┐
│           State Data                             │
├─────────────────────────────────────────────────┤
│  current_state:  EventState                     │
│  transitions:    Vec<StateTransition>           │
│    from_state:   EventState                     │
│    to_state:     EventState                     │
│    timestamp:    Timestamp                      │
│    reason:       String (optional)              │
└─────────────────────────────────────────────────┘
```

**Rationale**: State transitions provide a complete audit trail for debugging
and compliance. The transition log is append-only.

## What Is Never Stored

### Credentials and Tokens

```
┌─────────────────────────────────────────────────┐
│           NEVER STORED                          │
├─────────────────────────────────────────────────┤
│  ✗ Authentication tokens (OAuth, JWT, API keys) │
│  ✗ Session cookies or session identifiers       │
│  ✗ Passwords or password hashes                 │
│  ✗ TLS certificates or private keys             │
│  ✗ Encryption keys (symmetric or asymmetric)    │
│  ✗ Signing keys                                  │
│  ✗ HSM references or key IDs                    │
│  ✗ Device attestation material                  │
└─────────────────────────────────────────────────┘
```

**Rationale**: The device may be compromised. Storing secrets in the journal
creates an attractive target and expands the blast radius of device theft.
Secrets belong in platform-secure storage (Keychain, Keystore, TPM).

### Personally Identifiable Information (PII)

The storage layer does not parse envelope bytes, so PII handling depends on
the envelope layer. However, the metadata layer avoids PII:

```
┌─────────────────────────────────────────────────┐
│           PII NOT IN METADATA                    │
├─────────────────────────────────────────────────┤
│  ✗ Real names                                   │
│  ✗ Email addresses                              │
│  ✗ Phone numbers                                │
│  ✗ IP addresses                                 │
│  ✗ Geolocation data                             │
│  ✗ Device serial numbers                        │
│  ✗ User account identifiers (beyond conv ID)    │
└─────────────────────────────────────────────────┘
```

**Rationale**: Metadata is used for state machine operation, not user
identification. Keeping PII out of metadata reduces exposure if the database
file is accessed.

### Derived or Computed Data

```
┌─────────────────────────────────────────────────┐
│           NOT STORED                            │
├─────────────────────────────────────────────────┤
│  ✗ Delivery confirmations (separate system)     │
│  ✗ Read receipts (separate system)              │
│  ✗ Backend acceptance records                   │
│  ✗ Network transport metadata                   │
│  ✗ Encryption/decryption results                │
│  ✗ Content hashes beyond fingerprint            │
└─────────────────────────────────────────────────┘
```

**Rationale**: The journal is a write-ahead log for recovery, not a system
of record for delivery status. Keeping it minimal reduces complexity and
storage requirements.

## Data Lifecycle

```
  ┌──────────┐
  │  CREATED  │  Envelope bytes + metadata written
  └────┬─────┘
       │
       │  append()
       ▼
  ┌──────────┐
  │  PENDING  │  Stored, awaiting processing
  └────┬─────┘
       │
       │  claim() / acknowledge() / reject() / discard()
       ▼
  ┌──────────────────┐
  │  TERMINAL         │  ACKNOWLEDGED / REJECTED / DEAD_LETTER / DISCARDED
  │  (retention age)  │
  └────┬─────────────┘
       │
       │  retention() / compact()
       ▼
  ┌──────────┐
  │  DELETED  │  Removed from journal, space reclaimed
  └──────────┘
```

### Retention Defaults

| State          | Default Retention | Configurable |
|----------------|-------------------|--------------|
| PENDING        | Indefinite        | Yes          |
| CLAIMED        | 7 days            | Yes          |
| ACKNOWLEDGED   | 90 days           | Yes          |
| REJECTED       | 90 days           | Yes          |
| DEAD_LETTER    | 30 days           | Yes          |
| DISCARDED      | 7 days            | Yes          |

## Envelope Bytes Ingestion Flow

```
  Caller provides envelope_bytes
       │
       ▼
  ┌──────────────────────┐
  │ Compute fingerprint   │
  │ SHA-256(envelope)     │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Assign EventId       │
  │ (monotonic counter)  │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Write to database     │
  │ (atomic transaction)  │
  │                       │
  │  id, state=PENDING,   │
  │  kind, conversation,  │
  │  timestamp,           │
  │  fingerprint,         │
  │  envelope_bytes,      │
  │  metadata             │
  └──────────────────────┘
```

## Compliance Notes

- The storage layer does not make compliance claims. Applications using the
  SDK must implement their own compliance measures (GDPR, CCPA, etc.).
- The storage layer provides tools (retention, compaction, discard) that
  applications can use to implement data deletion requirements.
- The storage layer does not encrypt data at rest. Applications requiring
  encryption should use envelope-level encryption or filesystem encryption.
