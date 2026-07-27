# Security Policy

## Supported Versions

| Version | Supported |
|---|---|
| 0.1.x | Yes (active development) |

## Reporting Vulnerabilities

If you discover a security vulnerability, please report it responsibly:

1. **Do not** open a public GitHub issue for security vulnerabilities
2. **Do not** include secrets, credentials, or private keys in reports
3. Email: [SECURITY_CONTACT_PLACEHOLDER@example.com]
4. Include: Description, reproduction steps, impact assessment

## SDK Security Principles

- The SDK runs on untrusted devices and must be designed for an adversarial environment
- The SDK must never embed permanent secrets, backend administrative credentials, or private keys
- Authentication uses short-lived, backend-issued tokens
- `unsafe` code is isolated to the FFI crate only
- Distributed binaries can be reverse-engineered — backend authorization must not rely on SDK secrecy

## Token Handling

- Session tokens are short-lived and backend-issued
- Tokens are stored in platform-specific secure storage (when implemented)
- Token refresh is handled through backend endpoints
- Tokens must never be logged, serialized to telemetry, or embedded in error reports

## Dependency Security

- `cargo-deny` enforces vulnerability checks
- Dependencies are audited via CI
- Git dependencies from unapproved sources are rejected
- License compliance is enforced

## Responsible Disclosure

We expect responsible disclosure and will respond within 72 hours of receiving a report.
