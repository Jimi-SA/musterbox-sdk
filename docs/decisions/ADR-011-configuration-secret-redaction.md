# ADR-011: Configuration Secret Redaction

## Status

Accepted

## Context

Configuration may accidentally contain secrets (API keys, database URLs, private keys). The SDK needs to:
- Detect potential secrets before displaying configuration
- Redact secrets in CLI output, debug logs, and diagnostics
- Never log secrets in plaintext
- Warn developers when secrets are detected in configuration

## Decision

**Keyword-based heuristic detection** with URL scheme detection.

### Detection Rules

1. **Keyword matching** (case-insensitive): `private_key`, `seed_phrase`, `mnemonic`, `database_url`, `admin_password`, `client_secret`, `wallet_secret`, `wallet_key`, `keycloak_admin`, `bearer `, `authorization`, `password`, `admin@musterbox`
2. **URL scheme detection**: `postgres://`, `mysql://`, `mongodb://`, `redis://`, `amqp://`, `sqlite://`
3. **PEM block detection**: `-----BEGIN...PRIVATE KEY-----`
4. **Long hex strings** (≥64 chars): Potential cryptographic keys

### Redaction Strategy

- `redact_config()` replaces detected secret values with `[REDACTED]`
- `redact_value()` checks a single value
- `looks_like_secret()` returns boolean for detection
- Non-secret fields are preserved unchanged

### Validation Integration

The security validation stage (`validate_security`) uses the same detection logic to warn about secrets in `game_id` and `display_name` fields.

## Consequences

- Secrets are never displayed in CLI output by default
- False positives are acceptable (better safe than sorry)
- The detection list can be expanded without changing the API
- Redacted output is safe to include in logs and CI output

## Limitations

- Heuristic-based: cannot detect all possible secrets
- Encoded secrets (base64, hex) may evade detection
- Secrets in non-inspected fields are not detected

## Alternatives Considered

- **Static analysis integration**: Deferred to a future ADR
- **Vault integration**: Out of scope for SDK configuration
- **Environment variable references**: Considered but rejected (adds indirection)
