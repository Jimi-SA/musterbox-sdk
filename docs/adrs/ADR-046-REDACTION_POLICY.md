# ADR-046: Redaction Policy for All Sensitive Material

## Status

Accepted

## Date

2026-07-29

## Context

The MusterBox SDK handles sensitive data — access tokens, refresh tokens,
device identities, message payloads, and internal metadata. When the SDK
produces logs, error messages, metrics labels, diagnostic dumps, or crash
reports, this sensitive data may be inadvertently exposed.

Specific scenarios that motivate a formal redaction policy:

- **Debug logging**: A developer enables trace logging and credentials appear
  in the log output, which is then attached to a bug report.
- **Error messages**: An error contains the full URL with a query parameter
  that includes an auth token.
- **Metrics labels**: A metric tag includes a device ID or user identifier
  that should not be exported to an observability pipeline.
- **Crash dump**: A panic message contains a serialized envelope with
  unencrypted payload data.
- **Support diagnostics**: A diagnostic bundle intended for support engineers
  includes token values or message contents.

Without a consistent redaction policy, sensitive data leaks are a matter of
"when" not "if". Ad-hoc redaction (e.g., "remember to strip tokens before
sharing logs") is unreliable.

## Decision

All SDK output that may be observed by humans or external systems (logs,
metrics, errors, diagnostics) passes through a mandatory redaction layer.
The policy defines what is redacted, how it is redacted, and where redaction
is applied.

### Redaction Categories

| Category | Examples | Redaction Method |
|----------|----------|------------------|
| **Credentials** | Access tokens, refresh tokens, API keys | Replace with `[REDACTED_CREDENTIAL]` |
| **Identities** | Device IDs, user IDs, session IDs | Replace with `[REDACTED_ID:n]` (consistent per session) |
| **Secrets** | Encryption keys, signing keys, passwords | Replace with `[REDACTED_SECRET]` |
| **Payloads** | Message content, envelope bytes | Replace with `[REDACTED_PAYLOAD:n_bytes]` |
| **Network addresses** | IP addresses, internal hostnames | Replace with `[REDACTED_ADDR]` |
| **Tokens in URLs** | `?token=abc` or `Authorization: Bearer xyz` | Replace value portion |

### Redaction Layer Architecture

```
Application / External Observer
              │
              v
┌─────────────────────────────────┐
│     Output Channel (log,        │
│     metric, error, diagnostic)  │
└──────────────┬──────────────────┘
               │
               v
┌─────────────────────────────────┐
│       Redaction Layer            │
│  ┌───────────────────────────┐  │
│  │  Structured Redactor       │  │
│  │  - Type-aware redaction   │  │
│  │  - Pattern-based fallback │  │
│  └───────────────────────────┘  │
└──────────────┬──────────────────┘
               │
               v
┌─────────────────────────────────┐
│     SDK Internal Code            │
│     (logs, errors, metrics)      │
└─────────────────────────────────┘
```

### Redaction Implementation

#### Structured Redaction (Preferred)

Types that implement `Redact` specify how their sensitive fields are redacted:

```rust
pub trait Redact {
    type Redacted: std::fmt::Display + Serialize;
    fn redact(&self) -> Self::Redacted;
}

impl Redact for AccessToken {
    type Redacted = RedactedToken;

    fn redact(&self) -> Self::Redacted {
        RedactedToken {
            prefix: self.value.chars().take(4).collect(),
            suffix: self.value.chars().rev().take(4).collect::<String>()
                     .chars().rev().collect(),
            expires_at: self.expires_at,
        }
    }
}

#[derive(Serialize)]
pub struct RedactedToken {
    /// First 4 characters (for identification in logs).
    pub prefix: String,
    /// Last 4 characters.
    pub suffix: String,
    pub expires_at: DateTime<Utc>,
}
```

#### Fallback: Pattern-Based Redaction

For unstructured output (e.g., raw `Display` implementations, dynamic strings),
a regex-based redactor runs:

```rust
pub struct PatternRedactor {
    patterns: Vec<(Regex, &'static str)>,
}

impl PatternRedactor {
    pub fn redact(&self, input: &str) -> String {
        let mut result = input.to_string();
        for (pattern, replacement) in &self.patterns {
            result = pattern.replace_all(&result, *replacement).to_string();
        }
        result
    }
}
```

Default patterns:

| Pattern | Replacement |
|---------|-------------|
| `Bearer\s+[A-Za-z0-9\-._~+/]+=*` | `Bearer [REDACTED_CREDENTIAL]` |
| `token=[A-Za-z0-9\-._~+/]+` | `token=[REDACTED_CREDENTIAL]` |
| `api_key=[A-Za-z0-9]+` | `api_key=[REDACTED_CREDENTIAL]` |
| `[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}` | `[REDACTED_ADDR]` |

### Where Redaction Applies

1. **All logging macros** (`log::info!`, `log::error!`, etc.): Redacted before
   the log record is emitted. A custom `Log` implementation wraps the target
   logger.
2. **Error types**: Errors implement `Display` with redaction built in.
   The `std::error::Error` sources are recursively redacted.
3. **Metrics labels**: Label values that match sensitive patterns are rejected
   at the metrics recording boundary.
4. **Diagnostic dumps**: The `DiagnosticBundle` serialization passes through
   the redaction layer before writing to disk or network.
5. **Debug output**: `Debug` implementations on sensitive types use `.redact()`
   instead of raw field access.

### Testing Redaction

```rust
#[test]
fn access_token_redacted_in_logs() {
    let token = AccessToken {
        value: "secret-token-12345".into(),
        expires_at: Utc::now() + Duration::from_secs(3600),
        token_type: "Bearer".into(),
    };

    let log_line = format!("Connecting with token: {}", token.redact());
    assert!(!log_line.contains("secret-token-12345"));
    assert!(log_line.contains("REDACTED"));
}

#[test]
fn pattern_redactor_catches_bearer_tokens() {
    let redactor = PatternRedactor::default();
    let input = "Authorization: Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0";
    let output = redactor.redact(input);
    assert!(output.contains("[REDACTED_CREDENTIAL]"));
    assert!(!output.contains("eyJhbGci"));
}
```

### What Is NOT Redacted

- Error codes and error types (e.g., `StorageError::Corruption`)
- Operation names and durations
- Event counts and throughput metrics
- Configuration keys (but not their sensitive values)
- SDK version and build metadata

## Consequences

### Positive

- **Defense against accidental exposure**: Even if a developer logs a
  sensitive value, the redaction layer catches it before it reaches the
  output channel.
- **Consistent policy**: One policy, applied in one place, rather than ad-hoc
  redaction scattered across the codebase.
- **Auditability**: The redaction policy is documented and testable. Auditors
  can verify that sensitive data is properly handled.
- **Structured redaction preserves utility**: Redacted tokens retain their
  prefix/suffix for debugging while hiding the full value. Payload redaction
  preserves byte count for size correlation.
- **Pattern-based fallback**: Legacy or dynamic code paths that do not use
  typed redaction are still covered.

### Negative

- **Performance overhead**: Regex-based redaction adds CPU overhead to every
  log line. Mitigation: structured redaction (preferred) avoids regex entirely.
  Pattern-based redactor is only used for unstructured paths.
- **Developer friction**: Types that hold sensitive data must implement
  `Redact`. Forgetting to do so means sensitive data may not be redacted.
  Mitigation: a `#[must_use]` lint on raw sensitive fields.
- **Over-redaction risk**: Aggressive redaction could remove useful debugging
  information (e.g., redacting an IP address that is a local development
  address). Mitigation: the policy is configurable per environment
  (development vs. production redaction levels).
- **Testing burden**: Every sensitive type needs a redaction test. Mitigation:
  a proptest-based redaction fuzz test can validate redaction for arbitrary
  inputs.

### Risks

- **Redaction bypass**: If a code path formats a sensitive value before
  passing it to the redaction layer, the raw value may be visible in the
  formatted output. Mitigation: the `Redact` trait must be called _before_
  `Display` or `Debug` formatting. The SDK's logging macros enforce this by
  accepting `Redact` implementors and calling `.redact()` internally.
- **Pattern redactor false positives**: A regex pattern may match a
  non-sensitive value that happens to look like a token. Mitigation: patterns
  are reviewed and tested against known non-sensitive inputs. False positive
  reports trigger pattern refinement.
- **Diagnostic dump still contains sensitive data**: If the diagnostic
  serialization code path does not use the redaction layer, raw data leaks.
  Mitigation: the `DiagnosticBundle` type is the single entry point for all
  diagnostic output, and it enforces redaction.
