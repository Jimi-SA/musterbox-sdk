//! # musterbox-time
//!
//! Cross-platform time helpers for the SDK core.
//!
//! The SDK core timestamps events, lifecycle transitions and credentials with
//! wall-clock milliseconds (`std::time::SystemTime::now()`), and measures
//! monotonic durations with `std::time::Instant`. **Neither** is implemented on
//! `wasm32-unknown-unknown` — both panic at runtime ("time not implemented on
//! this platform") — so this crate is the single sanctioned entry point:
//!
//! - native targets → identical to the std equivalents (epoch ms / elapsed ms),
//! - `wasm32-unknown-unknown` → the browser wall clock (`Date.now()`) and the
//!   high-resolution monotonic clock (`performance.now()`).
//!
//! This is a platform portability layer, not business logic: native behavior
//! is unchanged, and the browser runtime gains a working clock.

#![forbid(unsafe_code)]
#![allow(
    clippy::pedantic,
    clippy::nursery,
    clippy::doc_markdown,
    clippy::module_name_repetitions
)]

/// Milliseconds since the UNIX epoch.
///
/// On `wasm32-unknown-unknown` the standard `SystemTime::now()` panics, so the
/// JS wall clock is used instead. On every other target this is exactly
/// `SystemTime::now()` converted to epoch milliseconds.
#[must_use]
pub fn now_ms() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now() as u64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64)
    }
}

/// Milliseconds since an arbitrary, monotonically non-decreasing origin.
///
/// On native targets this is `std::time::Instant` elapsed from the first call.
/// On `wasm32-unknown-unknown`, where even `Instant::now()` panics, it is the
/// high-resolution `performance.now()` clock, falling back to `Date.now()`.
#[must_use]
pub fn monotonic_now_ms() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.performance())
            .map_or_else(|| js_sys::Date::now() as u64, |p| p.now() as u64)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::OnceLock;
        static ORIGIN: OnceLock<std::time::Instant> = OnceLock::new();
        let origin = ORIGIN.get_or_init(std::time::Instant::now);
        origin.elapsed().as_millis() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_ms_is_a_recent_epoch() {
        let now = now_ms();
        assert!(now > 1_500_000_000_000, "epoch ms must be past 2017");
    }

    #[test]
    fn now_ms_advances_across_calls() {
        let a = now_ms();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let b = now_ms();
        assert!(b >= a);
    }

    #[test]
    fn monotonic_now_ms_is_non_decreasing() {
        let a = monotonic_now_ms();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let b = monotonic_now_ms();
        assert!(b >= a);
    }

    #[test]
    fn monotonic_now_ms_advances_after_sleep() {
        let a = monotonic_now_ms();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let b = monotonic_now_ms();
        assert!(b - a >= 20, "expected >= 20ms elapsed, got {}", b - a);
    }
}
