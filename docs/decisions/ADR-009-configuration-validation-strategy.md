# ADR-009: Configuration Validation Strategy

## Status

Accepted

## Context

Configuration errors can cause runtime failures, security issues, or silent misbehavior. The SDK needs a validation system that:
- Catches errors early (before runtime)
- Provides actionable diagnostics
- Supports different strictness levels (dev vs. production)
- Is deterministic and testable

## Decision

**Four-stage validation pipeline** with structured diagnostics:

1. **Structure validation** — Required sections exist, correct types
2. **Semantic validation** — Value ranges, consistency between fields
3. **Security validation** — Secret detection, unsafe production configs
4. **Compatibility validation** — Schema version support, unknown fields

### Validation Modes

| Mode | Unknown Fields | Invalid Values | Use Case |
|------|---------------|----------------|----------|
| `permissive` | Warn | Error | Early dev, migration |
| `standard` | Warn | Error | Default, all environments |
| `strict` | Error | Error | Production gates |

### Diagnostic Format

Each diagnostic includes:
- **Stable error code** (`MBX-CONFIG-NNN`) — never changes once published
- **Path** — dotted path to the problematic field
- **Severity** — error, warning, or info
- **Message** — human-readable description
- **Suggestion** — actionable fix (optional)

## Consequences

- Error codes are stable and can be used in CI scripts
- Warnings don't block configuration loading
- Errors block configuration loading (fail-fast)
- Diagnostics are structured data, not just strings

## Alternatives Considered

- **Single-pass validation**: Rejected because mixing concerns makes diagnostics harder to understand
- **External schema validation**: Rejected because JSON Schema alone cannot express cross-field constraints
- **Fail-on-first-error**: Rejected because developers need to see all issues at once
