# Observability Guide

## Overview

Observability in the MusterBox SDK is the ability to answer "what is happening inside the SDK, right now" from a deployed game. The SDK provides four complementary surfaces:

| Surface | Purpose | Example |
|---|---|---|
| Logs | Structured event records for debugging and tracing | `LogRecord` with level, target, message, fields |
| Metrics | Numerical snapshots of runtime behavior | Counters, gauges, histograms |
| Health | Status of SDK prerequisites and subsystems | Filesystem, SDK runtime checks |
| Bundles | Point-in-time export combining all of the above | `diagnostic-bundle-*.json` |

All observability is provided by the `musterbox-diagnostics` crate and surfaced through the `musterbox` CLI. It is fully local — no observability data is transmitted to any backend.

## The Diagnostics Crate

`crates/musterbox-diagnostics` is a `#![forbid(unsafe_code)]` crate with no backend dependencies. It exposes five modules:

- `logging` — in-memory structured log records and a bounded `LogSink`
- `metrics` — thread-safe `MetricsRegistry` with counters, gauges, and histograms
- `health` — `HealthChecker` and built-in checks
- `bundle` — `DiagnosticBundle` serialization
- `redaction` — `RedactionEngine` for sensitive fields

The crate is configured through the `DiagnosticsConfig` section of `musterbox.toml`:

```toml
[diagnostics]
enabled = true
log_level = "info"
metrics_enabled = true
health_check_interval_secs = 30
bundle_output_dir = "target/diagnostics"
```

## Logging

### Levels

`LogLevel` supports `trace`, `debug`, `info`, `warn`, and `error`. The default is `info`.

| Level | Use for |
|---|---|
| `trace` | Low-level internal tracing; high volume |
| `debug` | Structural details (redacted values show as `[REDACTED]`) |
| `info` | Normal lifecycle events (connect, session start, bundle generated) |
| `warn` | Recoverable anomalies (degraded health, missing optional files) |
| `error` | Failures that prevent the SDK from functioning |

### Structured Fields

Log records are structured, not free text:

```rust
use musterbox_diagnostics::{logging::LogSink, LogLevel};

let mut sink = LogSink::new(LogLevel::Debug);
sink.push(
    musterbox_diagnostics::logging::LogRecord::new(&LogLevel::Info, "musterbox-session", "session started")
        .with_field("game_id", "my-game-001")
        .with_field("environment", "sandbox")
        .with_location(file!(), line!()),
);
```

Each `LogRecord` contains `timestamp`, `level`, `target`, `message`, `fields`, `thread_id`, `file`, and `line`. `LogSink` is bounded at 10,000 records and supports `search`, `filter_by_level`, `drain`, and `clear`.

Sensitive values are masked before they enter the log path — see `docs/security/REDACTION_POLICY.md` and the `redaction` module below.

## Metrics

The `MetricsRegistry` is thread-safe and supports three metric types.

### Counters

Monotonically increasing values for events, using `Arc<AtomicU64>`:

```rust
let mut registry = MetricsRegistry::new();
let counter = registry.counter("events.forwarded");
counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
```

### Gauges

Current values such as buffer depth or connection state, using `Arc<Mutex<f64>>`:

```rust
let gauge = registry.gauge("pipeline.depth");
*guard = 3.0; // via registry.set_gauge("pipeline.depth", 3.0)
```

### Histograms

Latency or size distributions. Snapshots summarize `count`, `min`, `max`, `mean`, `p50`, `p95`, and `p99`:

```rust
registry.record_histogram("transport.handshake_ms", 42.0);
let snapshot = registry.snapshot();
```

A `MetricSnapshot` serializes to JSON with `counters`, `gauges`, `histograms`, and `timestamp` fields.

## Health Checks

The `health` module defines three statuses:

| Status | Meaning |
|---|---|
| `healthy` | Check passed; subsystem functioning |
| `degraded` | Check passed with caveats (e.g., missing optional file) |
| `unhealthy` | Check failed; subsystem non-functional |

Overall status is derived: any `unhealthy` makes the report `unhealthy`; otherwise any `degraded` makes it `degraded`; otherwise `healthy`.

Built-in checks:

- `FileSystemCheck` — verifies required paths exist and are writable.
- `SdkHealthCheck` — verifies the Rust toolchain and workspace root.

Custom checks implement the `Check` trait (`name()` and `run()`), and are registered on a `HealthChecker`:

```rust
use musterbox_diagnostics::health::{HealthChecker, FileSystemCheck, SdkHealthCheck};

let mut checker = HealthChecker::new();
checker.register(Box::new(FileSystemCheck::new(
    "filesystem",
    vec!["Cargo.toml".to_string(), "musterbox.toml".to_string()],
)));
checker.register(Box::new(SdkHealthCheck::new("sdk")));
let report = checker.run_all();
```

## CLI Commands

### `musterbox diagnostics generate`

Builds a diagnostic bundle with health checks, optional logs, metrics, and file captures:

```bash
musterbox diagnostics generate \
  --output target/diagnostics \
  --include-logs \
  --include-metrics \
  --include-files musterbox.toml
```

Options:

- `-o, --output <DIR>` — output directory (default: `target/diagnostics`)
- `--include-logs` — include in-memory log records
- `--include-metrics` — include a metric snapshot
- `--include-files <PATH>` — embed a file's contents (repeatable)

See `DIAGNOSTIC_BUNDLES.md` for the output format and schema.

### `musterbox diagnostics health`

Runs health checks and prints a report:

```bash
musterbox diagnostics health
musterbox diagnostics health --json
musterbox diagnostics health --check filesystem
musterbox diagnostics health --watch
```

Options:

- `--json` — machine-readable JSON output
- `--check <NAME>` — run only named checks (repeatable)
- `--watch` — re-run every 5 seconds until Ctrl+C

`--json` prints a serialized `HealthReport`; non-JSON mode exits with code 1 when the overall status is `unhealthy`.

## Redaction

The `RedactionEngine` masks sensitive fields before they reach output. Default redacted fields include `token`, `secret`, `password`, `credential`, `private_key`, `api_key`, `auth`, `seed`, `mnemonic`, and `signature`. Custom rules can be added for additional patterns:

```rust
use musterbox_diagnostics::redaction::{RedactionEngine, RedactionRule};

let mut engine = RedactionEngine::new();
engine.add_rule(RedactionRule::new(
    r"\b\d{4}-\d{4}-\d{4}-\d{4}\b",
    "****-****-****-****",
    &["card"],
));
```

## Integration Best Practices

1. **Set `log_level` from configuration** — resolve `sdk.log_level` (default `info`) once at startup and pass it to `LogSink::new`.
2. **Attach structured fields early** — include `game_id` and `environment` in every record; avoid parsing them out of messages later.
3. **Use counters for events, histograms for durations** — never encode latency as a counter.
4. **Register health checks at startup** — use `--watch` in a diagnostics session to observe health drift.
5. **Redact at the source** — never log raw tokens; rely on `RedactionEngine` as a safety net, not a primary control.
6. **Generate bundles on demand** — capture a bundle when a customer reports a problem; do not generate continuously (see bundle retention in `DIAGNOSTIC_BUNDLES.md`).
7. **Keep the CLI in CI output** — prefer `--json` for health output in pipelines so status is machine-parseable.

## See Also

- [`DIAGNOSTIC_BUNDLES.md`](./DIAGNOSTIC_BUNDLES.md)
- [`DOCTOR_COMMAND.md`](./DOCTOR_COMMAND.md)
- [`../security/REDACTION_POLICY.md`](../security/REDACTION_POLICY.md)
