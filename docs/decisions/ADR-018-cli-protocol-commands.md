# ADR-018: CLI Protocol Subcommand Architecture

## Status
Accepted

## Context
The SDK CLI needs protocol management commands that mirror the existing `config` subcommand pattern. Protocol commands should:
- Operate entirely locally (no network)
- Validate protocol messages against known schemas
- Provide inspection and debugging tools
- Support compatibility negotiation simulation

## Decision
- Protocol commands are grouped under `musterbox protocol <action>`
- 8 subcommands implemented:
  - `version` — Display current protocol version and limits
  - `registry` — List all 27 registered message kinds grouped by category
  - `validate` — Structural validation of a JSON protocol message file
  - `inspect` — Pretty-print and metadata extraction from a JSON message
  - `canonicalize` — Output JCS-normalized JSON form
  - `fingerprint` — Compute SHA-256 content fingerprint
  - `schema` — Output the JSON Schema for protocol messages
  - `negotiate` — Simulate version compatibility negotiation between two sets
- Validation checks: protocol version major, message_id presence/format, category validity, timestamp UTC suffix, required metadata fields
- The CLI depends on `musterbox-protocol` and `serde_json` only (no networking)

## Consequences
- Consistent CLI UX between config and protocol commands
- Local-only operation maintains the SDK's isolation principle
- Validation provides immediate feedback during development
- The `negotiate` command helps debug compatibility issues without a running server
- Adding new validation rules is localized to `cmd_protocol_validate`
