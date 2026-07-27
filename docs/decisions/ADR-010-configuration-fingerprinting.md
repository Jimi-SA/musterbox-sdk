# ADR-010: Configuration Fingerprinting

## Status

Accepted

## Context

The SDK needs to detect when configuration changes between runs for:
- Cache invalidation
- Audit logging
- Change detection in CI pipelines
- Debugging configuration drift

## Decision

**SHA-256 based deterministic fingerprinting** of normalized configuration.

### Process

1. Normalize the configuration (trim whitespace, resolve defaults, set schema_version to current)
2. Flatten to key=value pairs sorted by key
3. Concatenate with `;` separator
4. Hash with SHA-256
5. Output as `sha256:<hex>`

### Properties

- **Deterministic**: Same config always produces the same fingerprint
- **Order-independent**: BTreeMap ensures field ordering doesn't affect output
- **Stable across normalization**: Trimming and default resolution don't change the fingerprint
- **Secret-aware**: Secrets are NOT included in fingerprint computation (use `redact_config` before display)
- **Fast**: Single-pass hashing, no external dependencies

## Consequences

- Fingerprint changes on any meaningful configuration change
- Fingerprint is safe to include in logs and diagnostics
- Fingerprint is NOT reversible (one-way hash)
- Schema version bumps automatically change the fingerprint

## Alternatives Considered

- **CRC32**: Rejected due to collision risk in large config spaces
- **Git-style hashing**: Rejected due to complexity with no benefit
- **Content-addressed storage**: Out of scope for configuration fingerprinting
