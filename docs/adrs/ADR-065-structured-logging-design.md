# ADR-065: Structured Logging Design

## Status

Accepted

## Context

The MusterBox SDK currently relies on `tracing` text output. Human-readable text logs are difficult to parse in CI systems, hard to filter programmatically, and impossible to search reliably when combined with structured metadata. For a library that ships in-process diagnostics, consumers need logs that are machine-parseable out of the box.

## Decision

We replace free-form text output with structured, JSON-typed log records written to an in-memory ring buffer sink.

### Log Record

```rust
pub struct LogRecord {
    timestamp: SystemTime,
    level: LogLevel,
    target: String,
    message: String,
    fields: HashMap<String, Value>,
}
```

- `timestamp` — The time the record was created
- `level` — Enumerated log severity (trace, debug, info, warn, error)
- `target` — The module or subsystem that produced the record
- `message` — The human-readable message
- `fields` — Typed structured key/value pairs attached to the record

### Sink

```rust
pub struct LogSink {
    buffer: RingBuffer<LogRecord>,
    capacity: usize, // fixed at 10,000
}
```

- The ring buffer is bounded at **10,000 records**; oldest records are evicted when the buffer is full.
- The sink is thread-safe and lock-free on the write path where possible.
- Records serialize to JSON via `serde_json` for export and diagnostics bundles.

### Integration

- The existing `tracing` spans remain for internal instrumentation, but a custom layer forwards `tracing` events into `LogSink`.
- The ring buffer contents are flushed into `DiagnosticBundle` on demand (see ADR-068).

## Consequences

### Positive

- **Machine-parseable** — Logs serialize to JSON and can be consumed by any tooling.
- **Bounded memory** — The 10,000-record cap prevents unbounded log growth in long-running processes.
- **Searchable** — Structured fields allow filtering by level, target, and arbitrary field values.
- **Consistent schema** — Every record carries the same fields, simplifying aggregation.

### Negative

- **Overhead** — Structuring and serializing every record costs more than a text write.
- **Lossy retention** — Records beyond the ring buffer capacity are permanently dropped.

### Risks

- A ring buffer that evicts records can hide early failures. Mitigation: expose eviction counts as a metric and allow larger capacities via configuration.
- Field values may accidentally contain sensitive data. Mitigation: all field keys pass through the redaction engine (see ADR-070) before writing.
