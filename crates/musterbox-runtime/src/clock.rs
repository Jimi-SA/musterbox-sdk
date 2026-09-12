//! SDK-owned clock abstraction.

use std::time::Duration;

/// Trait for measuring monotonic durations and obtaining current time.
pub trait Clock: Send + Sync {
    /// Returns the elapsed monotonic duration since an arbitrary origin.
    fn now_monotonic(&self) -> Duration;

    /// Returns the elapsed duration since a reference instant.
    fn elapsed(&self, since: Duration) -> Duration {
        self.now_monotonic().saturating_sub(since)
    }
}

/// System clock using monotonic time.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_monotonic(&self) -> Duration {
        Duration::from_millis(musterbox_time::monotonic_now_ms())
    }
}

/// Manual clock controlled by tests.
///
/// Does not advance automatically. Must be explicitly advanced.
#[derive(Default)]
pub struct ManualClock {
    elapsed: Duration,
}

impl ManualClock {
    #[must_use]
    pub fn new() -> Self {
        Self {
            elapsed: Duration::ZERO,
        }
    }

    /// Advance the clock by a given duration.
    pub fn advance(&mut self, duration: Duration) {
        self.elapsed += duration;
    }

    /// Set the clock to a specific elapsed duration.
    pub fn set_elapsed(&mut self, duration: Duration) {
        self.elapsed = duration;
    }

    /// Returns the total elapsed time.
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }
}

impl Clock for ManualClock {
    fn now_monotonic(&self) -> Duration {
        self.elapsed
    }

    fn elapsed(&self, _since: Duration) -> Duration {
        self.elapsed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_clock_returns_instant() {
        let clock = SystemClock;
        let t = clock.now_monotonic();
        std::thread::sleep(Duration::from_millis(1));
        assert!(clock.elapsed(t) >= Duration::from_millis(1));
    }

    #[test]
    fn manual_clock_starts_at_zero() {
        let clock = ManualClock::new();
        assert_eq!(clock.elapsed(), Duration::ZERO);
    }

    #[test]
    fn manual_clock_advances() {
        let mut clock = ManualClock::new();
        clock.advance(Duration::from_secs(5));
        assert_eq!(clock.elapsed(), Duration::from_secs(5));
        clock.advance(Duration::from_secs(3));
        assert_eq!(clock.elapsed(), Duration::from_secs(8));
    }

    #[test]
    fn manual_clock_set_elapsed() {
        let mut clock = ManualClock::new();
        clock.set_elapsed(Duration::from_secs(100));
        assert_eq!(clock.elapsed(), Duration::from_secs(100));
    }

    #[test]
    fn manual_clock_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<ManualClock>();
    }
}
