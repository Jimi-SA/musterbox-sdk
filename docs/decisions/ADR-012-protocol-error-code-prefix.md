# ADR-012: Protocol Error Code Prefix Convention

## Status
Accepted

## Context
The protocol crate defines 25 error codes (MBX-PROTOCOL-001 through MBX-PROTOCOL-025). Each code must be stable once published, have a human-readable description, and map to a default retry directive and severity level.

The configuration crate established the `MBX-CONFIG-NNN` prefix convention (ADR-008). The protocol crate follows the same pattern with `MBX-PROTOCOL-NNN`.

## Decision
- All protocol error codes use the prefix `MBX-PROTOCOL-` followed by a zero-padded 3-digit number
- Codes are assigned sequentially starting from 001
- Once a code is assigned and published, the numeric value and prefix are permanent
- The string representation is `MBX-PROTOCOL-NNN` (e.g., `MBX-PROTOCOL-001`)
- Codes are NOT reused even if the corresponding variant is deprecated
- Each code has a `description()` returning a human-readable string
- Each code has a `default_retry()` returning a `RetryDirective`
- Each code has a `severity()` returning an `ErrorSeverity`

## Consequences
- Clients can pattern-match on stable codes without version coupling
- Logs and diagnostics reference stable codes that survive protocol evolution
- Adding new codes is non-breaking; removing codes is a major version change
- The `ProtocolErrorCode` enum in Rust provides compile-time exhaustiveness checking
