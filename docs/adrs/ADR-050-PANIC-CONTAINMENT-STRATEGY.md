# ADR-050: Panic Containment Strategy

## Status

Accepted

## Context

Rust panics must never propagate across the C ABI boundary. Doing so is undefined behavior and will crash or corrupt the hosting process. The FFI layer must guarantee that every extern function catches any panic and converts it to a recoverable error code.

## Decision

Every FFI extern function wraps its body in a `catch_unwind(AssertUnwindSafe(|| { ... }))` block:

```rust
#[unsafe(no_mangle)]
pub unsafe extern "C" fn musterbox_tick(
    handle: *mut MusterBoxSdkHandle,
    budget_us: u64,
) -> MusterBoxFfiStatus {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // ... actual work ...
    }));
    match result {
        Ok(status) => status,
        Err(_) => {
            eprintln!("[musterbox] PANIC in musterbox_tick");
            MusterBoxFfiStatus::MBX_FFI_PANIC_CAUGHT
        }
    }
}
```

### Design rules

1. Every `extern "C" fn` must use `catch_unwind`.
2. The closure captures all parameters by value (or `AssertUnwindSafe` reference).
3. Panic messages are logged to stderr but never exposed to the caller (to avoid leaking internal state).
4. The SDK instance is left in a valid state after a caught panic — the `Mutex` is not poisoned (panic is contained within the closure).
5. The FFI returns `MBX_FFI_PANIC_CAUGHT` to signal that the operation did not complete.
6. Internal SDK methods (non-FFI) may still panic on programming errors but these should be caught by FFI wrappers.

### AssertUnwindSafe safety

`catch_unwind` requires `UnwindSafe`. FFI closures capture raw pointers and mutable references which are not automatically `UnwindSafe`. `AssertUnwindSafe` is used to assert that:
- The panic is caught before any data corruption propagates.
- The SDK can recover (locked Mutex is released when the closure drops).
- No invariants are violated (SDK operations are transactional).

## Consequences

- Zero panics across FFI boundary — guaranteed.
- Callers do not need to understand Rust panic semantics.
- Slight code duplication (every extern function has a `catch_unwind` wrapper).
- If a panic does occur, the operation fails with `PANIC_CAUGHT` and the SDK remains usable.
- `AssertUnwindSafe` skips some compiler safety checks; careful review of each closure body is required.

## Alternatives Considered

- **`set_catch_unwind` hook**: Not fine-grained enough; affects all panics in the process.
- **Abort on panic**: Loses the opportunity to recover and report.
- **No containment**: Undefined behavior — rejected outright.
