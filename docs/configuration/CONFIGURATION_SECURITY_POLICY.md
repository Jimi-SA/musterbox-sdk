# Configuration Security Policy

## Principles

1. **No secrets in configuration files** — Configuration is committed to version control. Secrets must not appear in configuration.
2. **Defense in depth** — Multiple layers of detection: parsing, validation, redaction, logging.
3. **Fail securely** — Invalid configurations are rejected, not silently accepted.

## Secret Detection

The SDK automatically detects potential secrets in configuration values using:

### Keyword Detection (case-insensitive)
- `private_key`, `seed_phrase`, `mnemonic`
- `database_url`, `admin_password`, `client_secret`
- `wallet_secret`, `wallet_key`
- `keycloak_admin`, `admin@musterbox`
- `password`, `bearer`, `authorization`

### Pattern Detection
- PEM blocks: `-----BEGIN...PRIVATE KEY-----`
- Long hex strings (≥64 characters)
- Connection string URLs: `postgres://`, `mysql://`, `mongodb://`, `redis://`, `amqp://`, `sqlite://`

### Behavior
- **Validation**: Emits `MBX-CONFIG-016` (SuspiciousSecret) warning
- **Redaction**: Replaces detected values with `[REDACTED]` in display output
- **CLI**: All configuration display commands use redacted output by default

## Best Practices

### DO
- Use environment variables for secrets: `MY_API_KEY`
- Use placeholder values in config: `your-api-key-here`
- Use `musterbox config validate` before committing
- Review warnings before deployment

### DON'T
- Commit API keys, passwords, or tokens to configuration files
- Use production credentials in sandbox/staging configs
- Disable secret detection in CI pipelines
- Store secrets in configuration management systems

## Production Safety

The following settings trigger warnings in production environment:
- `log_level = "debug"` — May leak sensitive information
- Secret patterns in `game_id` or `display_name`
- Disabling diagnostics without explicit opt-out

## Reporting

If you discover a secret in a published configuration:
1. **Do not** create a public issue
2. Email security@musterbox.io with details
3. Rotate the exposed credential immediately
