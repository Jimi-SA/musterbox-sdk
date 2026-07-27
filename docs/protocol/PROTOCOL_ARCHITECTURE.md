# Protocol Architecture

## Overview

The MusterBox Protocol defines versioned message envelopes for SDK-to-platform communication. It is independent of the SDK crate version, configuration schema, and FFI ABI.

## Message Categories

| Category | Direction | Purpose |
|----------|-----------|---------|
| Command | Client→Platform | Request an action |
| Event | Client→Platform | Notify of something that happened |
| Response | Platform→Client | Result of a command |
| Acknowledgement | Platform→Client | Confirm receipt/processing |
| Error | Either | Describe a failure |
| Control | Either | Manage protocol state |

## Envelope Structure

Every message has:
- `protocol_version` — Major must match (currently 1), minor must be ≥ required
- `message_id` — Unique identifier (opaque string, max 128 chars)
- `created_at` — RFC 3339 UTC timestamp

## Version Compatibility

- Same major version = compatible
- Higher minor version = backward-compatible additions
- Different major version = incompatible

## Error Handling

All protocol errors use stable codes (`MBX-PROTOCOL-NNN`) with:
- Category (validation, protocol, compatibility, etc.)
- Severity (info, warning, error, critical)
- Retry directive (do-not-retry, retry-immediately, retry-after-ms-N, etc.)

## Constraints

| Constraint | Limit |
|-----------|-------|
| Max envelope size | 65,536 bytes |
| Max extensions | 16 |
| Max identifier length | 128 characters |
| Max string length | 8,192 characters |
| Max array entries | 1,024 |
| Max object properties | 128 |
| Max nesting depth | 10 |
