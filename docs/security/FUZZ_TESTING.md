# Fuzz Testing

## Overview

Fuzzing is a core part of the MusterBox SDK's security posture. Parser and FFI boundary code handles untrusted input — protocol messages, configuration files, transport payloads, and engine-supplied buffers — so it must never panic, assert, or crash regardless of input. This document describes the fuzzing philosophy, the two fuzz scripts, target crates, `cargo-fuzz` setup, CI integration, and how to interpret results.

## Fuzzing Philosophy

- **Inputs are hostile** — treat every byte from the network, filesystem, or engine as untrusted.
- **No panics at the boundary** — a panic in a parser or FFI layer is a denial of service, not a recoverable error.
- **Random + structured** — fuzzing combines deterministic unit tests with randomized input generation and, when `cargo-fuzz` is available, coverage-guided mutation.
- **Fail the build, not the runtime** — any crash found by fuzzing is fixed before merge; fuzzing is a blocking check, not a report.

## The Fuzz Scripts

### `scripts/fuzz-parsers.sh`

Fuzzes parser crates across the workspace. For each crate with a `fuzz/` directory it runs every fuzz target for up to 30 seconds:

```bash
bash scripts/fuzz-parsers.sh
```

Behavior:

- Iterates over `musterbox-config`, `musterbox-protocol`, and `musterbox-transport`.
- With `cargo-fuzz` installed, runs `cargo fuzz run <target> -- -max_total_time=30` and detects `crash`, `panic`, or `assert` output.
- Without `cargo-fuzz`, simulates by feeding random input to the crate and watching for panics.
- Exits non-zero if any crashes were found.

### `scripts/fuzz-ffi.sh`

Fuzzes the FFI boundary, which is where the SDK meets engine code. It first counts and lists `unsafe` blocks in `musterbox-ffi`, then runs the `ffi` fuzz target (or, without `cargo-fuzz`, edge-case tests for null pointers, empty buffers, large buffers, and random byte sequences):

```bash
bash scripts/fuzz-ffi.sh
```

Edge cases simulated without `cargo-fuzz`:

1. Null pointer handling
2. Empty buffer
3. Large buffer (1 MB)
4. Random byte sequences

Exits non-zero if any panics or crashes were found.

## Target Crates

| Crate | Coverage | Fuzz surface |
|---|---|---|
| `musterbox-config` | Configuration parser | TOML/config payloads, schema validation |
| `musterbox-protocol` | Protocol parser | JSON message envelopes, version negotiation |
| `musterbox-transport` | Transport parser | Frame/header parsing, URL and handshake inputs |
| `musterbox-ffi` | FFI boundary | Null pointers, empty/large buffers, random bytes, `unsafe` blocks |

## cargo-fuzz Setup

Install `cargo-fuzz` to enable coverage-guided fuzzing:

```bash
cargo install cargo-fuzz
```

Add a `fuzz/` target in a crate as follows:

```rust
// crates/musterbox-protocol/fuzz/fuzz_targets/parse.rs
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = musterbox_protocol::parse_bytes(data);
});
```

Then run it with the fuzz scripts or directly:

```bash
cargo fuzz run parse -- -max_total_time=120
```

The scripts degrade gracefully without `cargo-fuzz` — they fall back to random-input simulation so CI still exercises the boundary even on minimal runners.

## Running in CI

Fuzzing is not currently bound to every push because of runner cost. Recommended integration:

- **PR gate** — run both scripts with the random-input fallback on `ubuntu-latest` so any panic in the boundary fails the build:

  ```yaml
  - name: Fuzz parsers
    run: bash scripts/fuzz-parsers.sh
  - name: Fuzz FFI boundary
    run: bash scripts/fuzz-ffi.sh
  ```

- **Nightly** — install `cargo-fuzz` and run with the full `-max_total_time=30` targets on a schedule (e.g., `cron: '0 3 * * *'`).
- **Before release** — run the full fuzz suite on every target crate and require zero crashes.

## Interpreting Results

Each script ends with a summary:

```
=== Fuzzing Summary ===
  Targets found:  3
  Crashes found:  0
  Time elapsed:   95s
```

- **`Targets found: 0`** — the crate has no `fuzz_targets/*.rs`; add coverage for the crate's parsers.
- **`Crashes found: > 0`** — a fuzz target triggered a crash or panic. This is a release blocker.
- **`SKIP` / `SIMULATE`** — the crate or tooling was not available; random-input simulation ran instead.

When a crash is reported:

1. Note the target and exit output — it usually includes the panic location.
2. Minimize the crashing input using `cargo fuzz tmin` if available.
3. Fix the root cause (bounds check, error handling, input validation), never suppress the crash.
4. Add the crashing input as a regression unit test.
5. Re-run the script until it reports zero crashes.

## See Also

- [`FFI_SAFETY.md`](./FFI_SAFETY.md)
- [`DEPENDENCY_POLICY.md`](./DEPENDENCY_POLICY.md)
- [`../integration/DOCTOR_COMMAND.md`](../integration/DOCTOR_COMMAND.md)
