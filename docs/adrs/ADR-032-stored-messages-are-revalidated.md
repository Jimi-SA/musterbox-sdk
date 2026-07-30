# ADR-032: Stored Messages Are Revalidated

## Status

Accepted

## Date

2026-07-28

## Context

The event journal stores canonical envelope bytes and an integrity fingerprint
(SHA-256). When events are read from the journal for processing, delivery, or
recovery, a critical question arises: should the stored data be trusted?

Scenarios where stored data may be untrusted:

- **Device compromise**: An attacker with filesystem access can modify the
  database file, including envelope bytes and fingerprints.
- **Disk corruption**: Bit rot, bad sectors, or I/O errors can corrupt data
  silently.
- **Partial writes**: A crash during append could leave incomplete records
  (though WAL mode mitigates this).
- **Schema migration bugs**: A faulty migration could corrupt record data.
- **Backup restoration**: A backup from a different device or time may contain
  stale or tampered data.

Fingerprints detect accidental corruption but do not authenticate the data
source. A device owner can forge fingerprints for modified data. Therefore,
stored data must be treated as potentially untrusted.

## Decision

Every event read from the journal is revalidated before processing:

### Validation Pipeline

```
  Read event from journal
       |
       v
  +------------------------+
  | 1. Deserialize envelope |
  |    bytes                |
  |    FAIL -> MBX-STORAGE-007 |
  +-----------+------------+
              |
              v
  +------------------------+
  | 2. Recompute           |
  |    fingerprint          |
  |    SHA-256(envelope)    |
  +-----------+------------+
              |
              v
  +------------------------+
  | 3. Compare to stored    |
  |    fingerprint          |
  |    FAIL -> MBX-STORAGE-008 |
  +-----------+------------+
              |
              v
  +------------------------+
  | 4. Validate metadata    |
  |    JSON structure       |
  |    FAIL -> MBX-STORAGE-007 |
  +-----------+------------+
              |
              v
  +------------------------+
  | 5. Validate state       |
  |    transition           |
  |    FAIL -> MBX-STORAGE-041 |
  +-----------+------------+
              |
              v
  +------------------------+
  | 6. Return validated     |
  |    event to caller      |
  +------------------------+
```

### What Revalidation Checks

| Check               | Failure Code        | Severity |
|---------------------|---------------------|----------|
| Envelope deserializes | MBX-STORAGE-007    | High     |
| Fingerprint matches  | MBX-STORAGE-008    | Critical |
| Metadata JSON valid  | MBX-STORAGE-007    | High     |
| State transition valid | MBX-STORAGE-041  | High     |

### What Revalidation Does NOT Check

- **Envelope content validity**: The storage layer does not parse or validate
  the contents of envelope bytes. That is the envelope layer's responsibility.
- **Envelope encryption**: Encrypted envelopes are opaque blobs. Revalidation
  checks integrity, not decryptability.
- **Business logic**: Whether the event makes sense in context is not a
  storage concern.

### Failure Behavior

On revalidation failure:

1. The event is not returned to the caller.
2. The failure is logged with the event ID and failure type.
3. For corruption (MBX-STORAGE-008), the event is marked DEAD_LETTER.
4. For deserialization errors (MBX-STORAGE-007), the event is marked
   DEAD_LETTER.
5. The caller receives an error or a filtered result set.

```rust
pub fn claim(&self, request: ClaimRequest) -> Result<Vec<Lease>, StorageError> {
    let raw_events = self.claim_raw(request)?;

    let mut valid = Vec::with_capacity(raw_events.len());
    for event in raw_events {
        match self.validate(&event) {
            Ok(()) => valid.push(event),
            Err(e) => {
                log::warn!("Event {} failed validation: {}", event.id, e);
                self.dead_letter(event.id, DeadLetterReason::ValidationFailed)?;
            }
        }
    }

    Ok(valid)
}
```

### Performance Considerations

Revalidation adds overhead per event read:

- SHA-256 computation: ~1 microsecond per KB of envelope data
- JSON parse: ~0.5 microseconds per KB of metadata
- State check: ~0.1 microseconds (database index lookup)

For typical events (1-10 KB), revalidation adds ~2-15 microseconds per event.
This is negligible compared to network I/O for delivery.

### Optimization: Batch Validation

For high-throughput scenarios, batch validation amortizes overhead:

```rust
pub fn claim_validated(&self, request: ClaimRequest) -> Result<Vec<Lease>, StorageError> {
    let raw = self.claim_raw(request)?;
    let valid: Vec<Lease> = raw.par_iter()  // parallel validation
        .filter_map(|e| self.validate(e).ok().map(|_| e))
        .collect();
    Ok(valid)
}
```

## Consequences

### Positive

- **Defense in depth**: Even if the device is compromised, tampered events
  are detected before processing. The attacker must forge both the envelope
  bytes and the fingerprint, which requires understanding the storage format.
- **Corruption detection**: Accidental corruption (bit rot, I/O errors) is
  caught at the point of use, not just at rest.
- **No false trust**: The system explicitly does not trust its own storage.
  This matches the reality that the device owner has full filesystem access.
- **Consistent behavior**: Revalidation happens on every read path — claim,
  recovery query, and manual inspection — ensuring no code path skips it.

### Negative

- **CPU overhead**: SHA-256 computation on every read adds latency. For most
  use cases this is negligible, but for very large envelopes or very high
  throughput, it may be measurable.
- **No authentication**: Revalidation detects corruption but does not prove
  authenticity. A sophisticated attacker who knows the storage format can
  forge both data and fingerprint. End-to-end signatures are needed for
  authenticity.
- **Complexity**: The validation pipeline adds code paths that must be
  tested and maintained.

### Risks

- **Revalidation bypass**: If a code path reads events without going through
  the validation pipeline, tampered events could be processed. Mitigation:
  all read paths go through a single internal method that enforces validation.
- **Performance regression**: If envelope sizes grow significantly, SHA-256
  computation could become a bottleneck. Mitigation: configurable validation
  level (full, fingerprint-only, none) for performance-sensitive deployments.
