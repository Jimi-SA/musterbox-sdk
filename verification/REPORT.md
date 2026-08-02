# MusterBox SDK — Empirical Verification Report

Scope: the standalone `verification/` crate (this directory). It depends on the SDK crates
via `path = "../crates/..."` and **never modifies an SDK source file**. All test suites here
are written against the SDK's public API surface.

Status: **316 tests / 0 failures** across 13 test binaries.

| Stage | Suite | Count | Status |
|-------|-------|-------|--------|
| A.2   | Edge cases (`edge_*.rs`, 9 binaries) | 256 | PASS |
| A.3   | Property-based (`proptest.rs`) | 29 | PASS |
| A.4   | Deterministic fuzz (`fuzz.rs`) | 13 | PASS |
| A.5   | Stress (`stress.rs`) | 11 | PASS |
| A.6   | Loom model-checking (`loom_concurrency.rs`) | 7 | PASS |

Run everything with `cargo test` from this directory (~4 min; loom is ~2 min of it).

---

## 1. Confirmed behaviors

The verified correctness claims, by crate. Every item below is asserted by at least one
test in the suite.

### musterbox-config
- Validation: empty, whitespace-only, path-separator, and NUL-byte `game_id` are invalid;
  `game_id` over 128 chars is invalid; zero event-queue capacity, batch size, request /
  connect / shutdown timeouts are invalid; `retry_base > retry_max` is contradictory;
  unsupported schema versions are rejected; secret-like `game_id`s and production +
  debug logging produce warnings.
- Parse/serialize: TOML and JSON round-trip; missing `schema_version` or `game` section
  fails; bad environment enums fail; `normalize()` forces `schema_version = 1` and trims
  `game_id` and is idempotent; redaction is idempotent and hides secret values.
- Fingerprint: `compute_fingerprint` is a deterministic SHA-256 whose string form is
  `sha256:` + 64 hex chars (**71 chars total**) and changes when any config field changes.

### musterbox-protocol
- Message IDs: 1–128 chars, no control characters; deterministic serde.
- Timestamps: RFC 3339 UTC serde, ordering, rejects future timestamps.
- Sequences: next/zero handling, rejects `u64::MAX`, ranges require the same scope.
- `ProtocolValue`: validation rejects nesting beyond the depth limit (depth counts nesting
  levels), non-finite decimals, oversize strings; payload size bound enforced.
- Envelopes (command/event/ack/response) serde round-trips; ack statuses and response
  outcomes are stable; error-code strings are unique.
- Batching: push/drain; group namespacing; extension map capped at 16; oversize extension
  namespaces rejected.
- Hashing: canonical hash is a stable SHA-256; content fingerprint accepts/rejects hex.
- Capabilities: compatibility decision; registry has the default kinds.
- Version: current protocol version is `1.0.0`.

### musterbox-runtime
- Command queue: FIFO, bounded (full → error), clear, drain-all, oldest-age tracking.
- Event queue: strict priority `critical > operational > diagnostic`; critical events are
  never dropped, even at/over capacity; diagnostic drops are counted (`dropped_diagnostic`);
  zero capacity still accepts critical.
- Timers: schedule/execute/cancel/clear; capacity bound; zero deadline fires immediately;
  `execute_due` fires in non-decreasing deadline order.
- Lifecycle: invalid transitions rejected; start-twice fails; submit-after-stop rejected;
  health/diagnostics snapshots; manual clock + tick budget; threaded mode works.

### musterbox-storage
- Memory journal: append → pending; duplicate `message_id` rejected; claim respects
  `maximum_events`; acknowledge → terminal; wrong-owner acknowledge fails; reject and
  release return to pending; expired claims recover; dead-letter requeue cycle; **discard
  only valid from `Pending`**; retention removes expired DeadLetter/Discarded only;
  batch append is atomic; quota/diagnostics report correctly.
- Transition model: `pending → claimed` valid; terminal states are frozen; `is_valid_transition`
  and `valid_targets` agree.
- Retry schedules: `FixedInterval` returns `None` once `attempt >= max_attempts`;
  `ExponentialBackoff` is deterministic with zero jitter and bounded.

### musterbox-transport
- Correlation ids unique + `u64` round-trip; idempotency keys are v4-only; idempotency
  tracker is stable per operation.
- `RetryPolicy` bounds delays; `DoNotRetry` honored; `RetryState` tracks attempts.
- `ParsedMessage`: rejects missing/empty version or category, bad category, oversize payload.
- Redaction: sensitive headers matched case-insensitively, URL credentials, JSON-body key
  masking.
- Endpoint resolver local/custom override; user-agent format `MusterBox-SDK/0.1.0
  (Rust; protocol 1.0.0)`; client debug output hides secrets.

### musterbox-session
- Auth lifecycle: authenticate stores/returns; `has_valid_access_token`; logout clears;
  refresh before auth is an error; mock refresh success/failure paths.
- Refresh heuristic: `should_refresh` near expiry.
- Redaction: debug safe-view redacts tokens; token display never leaks the full token.

### musterbox-event-plane
- Sequence tracker: starts at 1; outbound allocation is monotonic and `allocate_outbound`
  updates `outbound_sent`; duplicate inbound rejected; oversize inbound gaps rejected;
  resume-from semantics.
- State machine: happy path; invalid transitions rejected; `current()` is the actual state
  and is unchanged by a failed transition; reset/terminal/error tracking; the full
  transition matrix is consistent.
- Heartbeat: healthy until `max_missed` exceeded; a pong resets the missed counter.

### musterbox-ffi
- ABI version major = 1; SDK version non-empty; protocol version `1.0.0`; null-handle /
  null-out / null-config guards; invalid-JSON config rejected; full start→submit→poll→
  shutdown→destroy lifecycle; empty payload rejected; status/diagnostics/tick JSON.

### musterbox-sdk / CLI
- `sdk version`, `sdk abi`, `protocol version`, `protocol validate`, `protocol negotiate`,
  `config generate/schema/validate/inspect/fingerprint`, `workspace info`, `doctor`,
  `diagnostics`, `testkit contracts`; unknown subcommands rejected; no-args prints usage;
  version flag matches the subcommand output.

---

## 2. Findings — behaviors that differ from a naive reading

Confirmed by this suite (and worth knowing when building on the SDK):

1. **JSON round-trip is not bit-exact for floats.** `serde_json`'s float parser is off by a
   few ULPs for some `f64` values — verified even for a direct
   `serde_json::from_str::<f64>` (`3.140928811867924e-87` comes back as
   `3.1409288118679243e-87`). Protocol-value round-trip tests therefore compare with a
   ≤8-ULP tolerance for `Decimal`. Upstream limitation, not an SDK bug.
2. **JSON collapses unsigned variants.** `ProtocolValue::Unsigned(u64)` values
   `≤ i64::MAX` deserialize back as `Integer` (JSON numbers carry no variant tag). The
   round-trip is value-preserving but variant-lossy; comparisons treat int/uint as
   numerically equal.
3. **`EventQueue` silently drops operational events when full** (returns `Ok`); only
   diagnostic drops are counted. The capacity check is a *non-atomic snapshot* (depth read
   and push are separate critical sections), so under concurrency the bound is approximate —
   a burst of racing non-critical pushes can over-accept. Loom-verified: critical is never
   affected, and the drop accounting always reconciles exactly.
4. **`poll_many(usize::MAX)` overflows** `Vec::with_capacity` (same for `TimerScheduler`'s
   large sweep semantics). Callers must pass a sane bound.
5. **Exponential backoff jitter can exceed `max_delay`** by up to `max/2` (jitter range is
   `+0..=max/2`). Bound assertions must allow for it; the monotonic-with-zero-jitter
   behavior is exact.
6. **`RetryState::evaluate` returns the error's retryability delay, not the policy's
   backoff.** A non-retryable error yields `DoNotRetry` even while attempts remain, and the
   delay derives from the error (`RateLimitExceeded` → 1 s), not from
   `ExponentialBackoff::delay_for_attempt`. Use `delay_for_attempt` explicitly if you want
   the policy schedule.
7. **`HeartbeatConfig::new(interval, timeout)` fixes `max_missed = 3`.** The two-argument
   constructor does not take a missed-count parameter.
8. **`RedactedToken`'s derived `Debug` wraps the value in quotes**, so substring checks for
   `"` are always true — use exact-format assertions. Short tokens render as the constant
   `[REDACTED]`; long tokens reveal only a 4-char prefix.
9. **Storage `discard()` is valid only from `Pending`.** `Claimed → Discarded` and
   `Acknowledged → Discarded` are rejected (`MBX-STORAGE-009`). To discard, either drop a
   still-pending message or reject the claim first.
10. **Storage retention never removes `Acknowledged` events** — they are the audit trail and
    stay until the journal is recreated. Retention removes expired `DeadLetter`/`Discarded`
    events only.
11. **SQLite `claim_pending` returns at most 64 events per request** (`ClaimRequest
    .maximum_events`); draining a larger backlog requires looping claims.
12. **`RefreshCoordinator` clears the in-progress flag before publishing the refreshed
    credential**, so a caller can observe the flag clear while the previous result is not yet
    visible; a new refresh can then start and simply recompute. Benign, but a real window.
13. **The heartbeat missed counter is only tight under a single timeout source.** With one
    monitor, `missed ≤ max_missed + 1` always. Multiple uncoordinated timeout sources
    escalate the counter by their combined call volume (each consecutive `fetch_add` reports
    `old+1 > max`). This is why the SDK serializes `check_timeout` through one monitor.
14. **`StateMachine::current()` returns the actual current state.** A rejected transition
    leaves it unchanged; a no-op target (current == target) can yield `Err` while the state
    equals the target, so assertions must compare against the recorded pre-transition state.

---

## 3. Coverage design

- **A.2 edge**: hand-written unit tests, one binary per crate, covering every public error
  path, boundary, and lifecycle transition found in the source.
- **A.3 proptest**: 29 properties over generated configs, fingerprints, protocol values,
  session tokens, queue/timer sequences, retry schedules, storage transitions, and
  heartbeat/sequence/state-machine sequences. Semantic comparison helpers (`value_semantic_eq`)
  implement the float-ULP and numeric-equality rules from §2.1–2.2; JSON objects with
  duplicate keys are compared as multisets.
- **A.4 fuzz**: 13 deterministic targets (SplitMix64-seeded, 20 000 iterations each) feeding
  random bytes to the config/protocol parsers, session redaction, event queue, timers,
  storage access and retry schedules, `RetryState::evaluate` with every error code, and
  event-plane random walks. No panics/overflows on any input.
- **A.5 stress**: real-thread, high-volume runs: 100 000-event priority-order soak, 4-thread
  producer/consumer (25 000 each, critical never lost, accounting reconciles), 50 000-timer
  deadline-order sweep, 1 000 000-outbound sequence monotonicity, 10 000-event memory and
  SQLite journal lifecycles (incl. claim looping, discard, and retention), retry exhaustion
  across many policies, backoff monotonicity/bounds, heartbeat tick/pong windows, 100 000-step
  state-machine walk, 100 000 redactions.
- **A.6 loom**: the SDK is **not loom-instrumented** (it uses `std::sync` primitives, which
  loom cannot reorder), so the seven models are faithful mirrors of the SDK algorithms built
  on `loom::sync` and exhaustively interleaved (`max_permutations = 100 000`):
  queue no-loss + accounting, queue drain priority order, heartbeat single-monitor bound,
  heartbeat multi-source escalation, refresh single-flight + publication, refresh
  flag-before-value window, timer exactly-once under racing schedulers. These verify the
  algorithms under *every* schedule, strictly stronger than the sampled A.5 schedules.

## 4. Known limitations

- The A.6 loom models validate the *algorithms*, not the exact `std::sync` implementations
  in the SDK (mirrors only; see above).
- JSON float round-trip tolerance (§2.1) means byte-for-byte protocol-value round-trips
  through JSON are not asserted — semantic equality is.
- Real network/transport endpoints are not exercised (mocked/TLS off); the CLI transport and
  WebSocket handshake paths are covered only at the parsing/validation level.
- The full suite runs against `[profile.test] opt-level = 0, debug = true` (faster builds);
  timing-sensitive stress assertions are designed to hold under that profile.
