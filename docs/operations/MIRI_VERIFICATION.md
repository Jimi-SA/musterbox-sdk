# Miri Verification

Miri is Rust's experimental interpreter that detects undefined behavior
(UB) at runtime: out-of-bounds accesses, use-after-free, invalid pointer
provenance (Stacked Borrows violations), and unsafe layout mistakes that even
valgrind-style tools miss.

## Why we run Miri

The FFI crate (`crates/musterbox-ffi`) is the unsafe bridge to Unity and Godot.
It leaks buffers across the FFI boundary and reclaims them on the C side. Two
classes of bug are specific to that layer and only Miri catches them:

1. **Pointer provenance (Stacked Borrows)** — reading a buffer through a
   `SharedReadOnly` tag and later mutating/`drop`-ing it through the same
   pointer violates the rules.
2. **Layout mismatch on deallocation** — reclaiming a `Vec` whose leaked
   capacity is larger than its length.

Both were found and fixed while enabling Miri (see below).

## How to run

A nightly toolchain with the `miri` component is required:

```bash
rustup toolchain install nightly --component miri
cargo +nightly miri test -p musterbox-ffi
```

For the FFI layer we pass one flag because the API is deliberately an FFI
"contract" with the caller:

```bash
MIRIFLAGS="-Zmiri-disable-isolation" \
  cargo +nightly miri test -p musterbox-ffi
```

- `-Zmiri-disable-isolation` — allows `clock_gettime(REALTIME)` used by
  `mio`/`tokio` (blocked under default isolation).

Leak detection is **enabled** (no `-Zmiri-ignore-leaks`): every allocation the
FFI layer hands to the caller is reclaimed by the tests via
`musterbox_string_free` / `musterbox_buffer_free`, so the run is fully clean —
zero UB *and* zero leaked allocations.

Expected result:

```
running 21 tests
test result: ok. 21 passed; 0 failed; ...
```

## What was fixed to pass

- `crates/musterbox-ffi/src/lib.rs`: all JSON buffers are now leaked through
  `leak_json_buffer`, which (a) hands out the raw **mutable** pointer
  (`as_mut_ptr`) so the eventual `Vec::from_raw_parts` in
  `musterbox_buffer_free` keeps valid `Unique` provenance, and (b) builds the
  `Vec` with exact capacity so deallocation layout matches the allocation
  layout.
- FFI ownership contract is exercised end-to-end: tests reclaim every returned
  buffer (`musterbox_buffer_free`), status error string
  (`CString::from_raw`), and version string, so Miri's leak detector passes
  without suppression.

## CI

`.github/workflows/miri.yml` runs on a weekly schedule (and on every push/PR to
`main`) on a nightly toolchain:

- `cargo miri test -p musterbox-ffi`
- artifacts (test results/reports) are uploaded on success or failure

The gate fails the workflow if Miri reports any UB or any test failure.

## Scope

Miri currently targets `musterbox-ffi` (the unsafe boundary). The rest of the
workspace forbids `unsafe` via `[workspace.lints.rust] unsafe_code = "forbid"`
(see `Cargo.toml`), so the FFI crate is the only location where runtime UB is
possible. Expand the matrix in `miri.yml` if additional `unsafe` surfaces are
introduced.
