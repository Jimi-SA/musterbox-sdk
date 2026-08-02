# ADR-066: Metrics Registry Design

## Status

Accepted

## Context

The MusterBox SDK needs runtime observability — how many events were sent, how long operations took, current buffer sizes — without requiring consumers to stand up an external monitoring stack. Metrics must be cheap to record on hot paths and available for inspection or export at any time.

## Decision

We implement an in-process `MetricsRegistry` supporting counters, gauges, and histograms.

### Registry

```rust
pub struct MetricsRegistry {
    counters: HashMap<MetricKey, AtomicCounter>,
    gauges: HashMap<MetricKey, Arc<Mutex<Gauge>>>,
    histograms: HashMap<MetricKey, Histogram>,
}
```

### Metric Types

1. **Counters** — Monotonic totals backed by atomics (e.g., total events sent, errors raised).
2. **Gauges** — Current values protected by a `Mutex` (e.g., active sessions, buffer depth).
3. **Histograms** — Bounded distributions of observed values (e.g., request latency, batch size) with fixed buckets.

### Behavior

- All metrics are registered by name at registry creation; lookups resolve to typed handles.
- Counters use lock-free atomics; gauges are `Mutex`-protected; histograms use fixed, pre-allocated buckets.
- The registry provides a `snapshot()` method that serializes all metrics to a JSON structure for export (see ADR-068).
- The registry is `Send + Sync` and safe to share across threads.

## Consequences

### Positive

- **No external dependencies** — Metrics work in-process with no monitoring stack required.
- **Thread-safe** — Atomics and mutexes keep all access safe from concurrent tasks.
- **Snapshot-able** — A single call produces a complete JSON view of runtime state.
- **Low overhead** — Hot-path counter increments avoid locks.

### Negative

- **Not a full telemetry system** — No distributed tracing, aggregation, or alerting.
- **Fixed bucket histograms** — Cannot represent arbitrary percentiles without predefined buckets.

### Risks

- Gauge mutex contention under high concurrency. Mitigation: prefer counters for hot paths and keep gauges short-lived in their critical sections.
- Metric cardinality can grow unboundedly if dynamic names are used. Mitigation: metric names must be registered statically at startup.
