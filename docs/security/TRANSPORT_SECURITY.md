# Transport Security

## TLS Enforcement

The `musterbox-transport` crate uses `reqwest` with the `rustls-tls` feature (pure Rust TLS via `rustls`). Key properties:

- **No OpenSSL dependency**: Avoids licensing (LGPL) and cross-compilation issues.
- **No native TLS**: Works identically on Windows (no SChannel), macOS (no SecureTransport), and Linux.
- **TLS 1.2/1.3**: `rustls` supports TLS 1.2 and 1.3 by default.
- **Certificate verification**: Enabled by default; verifies against webpki roots.

## Header Redaction

The following headers are redacted in all logs (replaced with `[REDACTED]`):

- `Authorization`
- `Cookie`
- `Set-Cookie`
- `X-Api-Key`
- `X-Auth-Token`
- `Proxy-Authorization`

## Body Redaction

The following JSON body fields are redacted in debug logs:

- `token`, `access_token`, `refresh_token`
- `secret`, `password`, `passphrase`
- `api_key`, `apiKey`
- `private_key`, `privateKey`
- `client_secret`, `clientSecret`
- `authorization_code`, `auth_code`
- `credential`, `credentials`

URLs containing credentials are also redacted before logging.

## Correlation IDs

Every request generates a `Correlation-Id` (UUIDv4) header. This ID is:

1. Generated for each logical request.
2. Logged in all tracing spans associated with the request.
3. Preserved across retries of the same request.
4. Returned in error responses for server-side correlation.

## Idempotency Guarantees

- Mutating operations (PUT, POST, PATCH) can opt into idempotency key generation.
- The `Idempotency-Key` header contains a UUIDv4.
- The same key is reused across retries of the same logical operation.
- The server uses the key to detect and reject duplicate requests.
- See ADR-034 for detailed design.

## No Secrets in Code

- No hardcoded API keys, tokens, or passwords.
- No hardcoded backend URLs (environment-based resolution only).
- All credentials must be provided at runtime through configuration or authentication callbacks.
