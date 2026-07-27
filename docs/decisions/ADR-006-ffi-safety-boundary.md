# ADR-006 — FFI Safety Boundary

## Status

Accepted

## Context

Cross-language FFI is inherently dangerous. Rust references, panic unwinding, and memory ownership mismatches can cause undefined behavior. Different engines have different ABIs and calling conventions.

## Decision

All `unsafe` code is isolated to `musterbox-ffi`. The FFI layer uses:

- Opaque handles (no internal state exposed)
- Explicit memory ownership (caller owns allocated memory)
- Panic containment (all panics caught before crossing FFI boundary)
- No Rust references across FFI
- No unwinding across language boundaries
- Fixed-width integer types only
- ABI versioning for compatibility checking

## Consequences

- FFI bugs are contained within one crate
- Engine adapters interact only with safe C ABI
- Memory safety is verifiable at the FFI boundary
- ABI breaks are detected and rejected at load time
