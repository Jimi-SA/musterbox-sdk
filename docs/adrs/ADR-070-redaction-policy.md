# ADR-070: Redaction Policy

## Status

Accepted

## Context

Tokens, API keys, credentials, and other sensitive values routinely appear in log fields, environment variables, and configuration files. If any of these leak into logs, diagnostic bundles, or exported metrics, they become an immediate security incident. Redaction must be a default behavior of every diagnostics path, not an opt-in afterthought.

## Decision

We implement a `RedactionEngine` with field-name-based redaction plus regex rules, applied automatically at bundle generation (see ADR-068) and on all diagnostics output.

### Redaction Engine

```rust
pub struct RedactionEngine {
    field_rules: HashMap<String, RedactAction>,
    regex_rules: Vec<RegexRule>,
}
```

### Rule Types

1. **Field-name rules** — Any key whose name matches a sensitive pattern (e.g., `token`, `secret`, `api_key`, `password`, `credential`, `authorization`) is replaced with a redacted placeholder such as `[REDACTED]`.
2. **Regex rules** — Regular expressions match known secret formats (e.g., `sk-...`, JWT payloads, bearer tokens) inside arbitrary string values and replace the matched portions.

### Application

- Redaction runs on every log record before it is written to the ring buffer.
- Redaction runs on environment variables and file contents before they enter a `DiagnosticBundle`.
- Redaction runs on metrics snapshots before export.
- The engine is extensible: new field rules and regex rules can be registered programmatically or via configuration.

## Consequences

### Positive

- **Sensitive data never in bundles** — Every export path is redacted by default.
- **Extensible rules** — New secret shapes are handled by adding a rule, not changing the engine.
- **Covers environment variables** — The highest-risk source of credential leakage is handled explicitly.
- **Defense in depth** — Field-name and regex layers catch different leak vectors.

### Negative

- **Over-redaction risk** — Aggressive rules may redact legitimate, non-sensitive values.
- **Performance cost** — Regex matching on every record adds overhead to hot paths.

### Risks

- Regex rules can produce false negatives for novel secret formats. Mitigation: keep rules auditable, add tests per rule, and support a configurable severity level.
- Over-redaction can hide the values engineers need to debug. Mitigation: allow scoped exemptions that are themselves audited and logged.
