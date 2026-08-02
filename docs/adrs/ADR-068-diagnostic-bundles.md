# ADR-068: Diagnostic Bundles

## Status

Accepted

## Context

When a customer or support engineer reports an issue, they rarely can provide a complete picture of what happened. Symptoms are scattered across health reports, logs, metrics, configuration, and filesystem state. Manually collecting these is slow, error-prone, and risks leaking sensitive data. Support needs a single artifact that captures everything in one place.

## Decision

We implement `DiagnosticBundle`, a self-contained JSON file that collects all observability into one redacted artifact.

### Bundle Contents

A `DiagnosticBundle` contains:

1. **System info** — OS, architecture, Rust toolchain, SDK version
2. **Health** — The aggregated `HealthReport` (see ADR-067)
3. **Metrics** — The metrics registry snapshot (see ADR-066)
4. **Logs** — The ring buffer log records (see ADR-065)
5. **Environment** — Redacted environment variables relevant to the SDK
6. **Files** — Redacted excerpts of SDK configuration and state files

### Design

```rust
pub struct DiagnosticBundle {
    id: BundleId,          // timestamped unique identifier
    created_at: SystemTime,
    sdk_version: String,
    system_info: SystemInfo,
    health: HealthReport,
    metrics: MetricsSnapshot,
    logs: Vec<LogRecord>,
    environment: RedactedMap,
    files: Vec<RedactedFile>,
}
```

- Each bundle carries a **timestamped ID** (e.g., `mbdiag-20260731T120000-3f9a2c`) for traceability.
- Generation collects from each subsystem, runs everything through the redaction engine (see ADR-070), then serializes to a single JSON document.
- Generation is available both programmatically and via `musterbox diagnostics bundle`.

## Consequences

### Positive

- **Single-file debugging** — One JSON artifact contains the entire picture for support.
- **Redaction enforced** — No data enters the bundle without passing through the redaction engine.
- **Timestamped IDs** — Bundles are unique and traceable across sessions and tickets.
- **Self-contained** — No external lookup needed to interpret the bundle.

### Negative

- **File size** — A full bundle with 10,000 log records can be large.
- **Collection cost** — Snapshotting all subsystems has a non-trivial runtime cost.

### Risks

- Bundles may still capture sensitive data through unforeseen fields. Mitigation: layered redaction (field-name plus regex rules) and a dry-run review mode.
- Log records may be evicted from the ring buffer before a bundle is generated. Mitigation: expose eviction counters and allow bundles to trigger a fresh flush.
