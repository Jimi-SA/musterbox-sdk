/// Deterministic retry scheduling for durable event journal transport.
///
/// All implementations are deterministic: given the same inputs
/// `(attempt, now_ms)`, they always produce the same output.

// ── Retry Schedule Trait ───────────────────────────────────────────

/// Retry scheduling trait for future transport integration.
pub trait RetrySchedule: Send + Sync {
    /// Calculate the next attempt time based on attempt number.
    /// Returns `None` if no more retries should be attempted.
    fn next_attempt(&self, attempt: u32, now_ms: u64) -> Option<u64>;

    /// Maximum number of attempts before dead-lettering.
    fn max_attempts(&self) -> u32;
}

// ── Deterministic Hash ─────────────────────────────────────────────

/// Simple deterministic hash for jitter. Not cryptographic.
#[must_use]
fn deterministic_hash(attempt: u32) -> u32 {
    attempt.wrapping_mul(2_654_435_761) % 1000
}

// ── Exponential Backoff ────────────────────────────────────────────

/// Exponential backoff with jitter, bounded.
pub struct ExponentialBackoff {
    pub base_delay_ms: u64,
    pub max_delay_ms: u64,
    pub max_attempts: u32,
    /// Jitter fraction from `0.0` to `1.0`.
    pub jitter_fraction: f64,
}

impl Default for ExponentialBackoff {
    fn default() -> Self {
        Self {
            base_delay_ms: 500,
            max_delay_ms: 30_000,
            max_attempts: 10,
            jitter_fraction: 0.1,
        }
    }
}

impl RetrySchedule for ExponentialBackoff {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn next_attempt(&self, attempt: u32, now_ms: u64) -> Option<u64> {
        if attempt >= self.max_attempts {
            return None;
        }

        let exponent = attempt.min(6);
        let multiplier = 1u64 << exponent;
        let delay = self
            .base_delay_ms
            .saturating_mul(multiplier)
            .min(self.max_delay_ms);

        let hash = deterministic_hash(attempt);
        let jitter_amount = (delay as f64) * self.jitter_fraction * (f64::from(hash) / 1000.0);

        let final_delay = if attempt % 2 == 0 {
            delay.saturating_add(jitter_amount as u64)
        } else {
            delay.saturating_sub(jitter_amount as u64)
        };

        Some(now_ms + final_delay)
    }

    fn max_attempts(&self) -> u32 {
        self.max_attempts
    }
}

// ── Linear Backoff ─────────────────────────────────────────────────

/// Linear backoff, bounded.
pub struct LinearBackoff {
    pub base_delay_ms: u64,
    pub increment_ms: u64,
    pub max_delay_ms: u64,
    pub max_attempts: u32,
}

impl Default for LinearBackoff {
    fn default() -> Self {
        Self {
            base_delay_ms: 500,
            increment_ms: 250,
            max_delay_ms: 30_000,
            max_attempts: 10,
        }
    }
}

impl RetrySchedule for LinearBackoff {
    fn next_attempt(&self, attempt: u32, now_ms: u64) -> Option<u64> {
        if attempt >= self.max_attempts {
            return None;
        }

        let delay = self
            .base_delay_ms
            .saturating_add(self.increment_ms.saturating_mul(u64::from(attempt)))
            .min(self.max_delay_ms);

        Some(now_ms + delay)
    }

    fn max_attempts(&self) -> u32 {
        self.max_attempts
    }
}

// ── Fixed Interval ─────────────────────────────────────────────────

/// Fixed interval backoff.
pub struct FixedInterval {
    pub delay_ms: u64,
    pub max_attempts: u32,
}

impl Default for FixedInterval {
    fn default() -> Self {
        Self {
            delay_ms: 1_000,
            max_attempts: 10,
        }
    }
}

impl RetrySchedule for FixedInterval {
    fn next_attempt(&self, attempt: u32, now_ms: u64) -> Option<u64> {
        if attempt >= self.max_attempts {
            return None;
        }

        Some(now_ms + self.delay_ms)
    }

    fn max_attempts(&self) -> u32 {
        self.max_attempts
    }
}

// ── No Retry ───────────────────────────────────────────────────────

/// No retry — dead-letter immediately.
pub struct NoRetry;

impl RetrySchedule for NoRetry {
    fn next_attempt(&self, _attempt: u32, _now_ms: u64) -> Option<u64> {
        None
    }

    fn max_attempts(&self) -> u32 {
        1
    }
}

// ── Tests ──────────────────────────────────────────────────────────

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn exponential_backoff_increases_with_attempt() {
        let schedule = ExponentialBackoff {
            jitter_fraction: 0.0,
            max_delay_ms: u64::MAX,
            ..Default::default()
        };
        let now = 1_000_000;
        let mut prev = schedule.next_attempt(0, now).unwrap();
        for attempt in 1..schedule.max_attempts {
            let next = schedule.next_attempt(attempt, now).unwrap();
            assert!(next >= prev, "attempt {attempt}: {next} < {prev}");
            prev = next;
        }
    }

    #[test]
    fn exponential_backoff_respects_max_delay() {
        let schedule = ExponentialBackoff {
            base_delay_ms: 500,
            max_delay_ms: 5_000,
            max_attempts: 20,
            jitter_fraction: 0.0,
        };
        let now = 0;
        for attempt in 0..schedule.max_attempts {
            let next = schedule.next_attempt(attempt, now).unwrap();
            let delay = next - now;
            assert!(
                delay <= 5_000,
                "attempt {attempt}: delay {delay} exceeds max_delay_ms"
            );
        }
    }

    #[test]
    fn exponential_backoff_respects_max_attempts() {
        let schedule = ExponentialBackoff {
            max_attempts: 5,
            ..Default::default()
        };
        let now = 0;
        for attempt in 0..5 {
            assert!(
                schedule.next_attempt(attempt, now).is_some(),
                "attempt {attempt} should succeed"
            );
        }
        assert!(schedule.next_attempt(5, now).is_none());
        assert!(schedule.next_attempt(100, now).is_none());
    }

    #[test]
    fn linear_backoff_increases_linearly() {
        let schedule = LinearBackoff {
            base_delay_ms: 100,
            increment_ms: 50,
            max_delay_ms: 10_000,
            max_attempts: 20,
        };
        let now = 0;
        let first = schedule.next_attempt(0, now).unwrap();
        let second = schedule.next_attempt(1, now).unwrap();
        let third = schedule.next_attempt(2, now).unwrap();
        assert_eq!(first, 100);
        assert_eq!(second, 150);
        assert_eq!(third, 200);
    }

    #[test]
    fn fixed_interval_is_constant() {
        let schedule = FixedInterval {
            delay_ms: 2_000,
            max_attempts: 10,
        };
        let now = 100;
        for attempt in 0..10 {
            let next = schedule.next_attempt(attempt, now).unwrap();
            assert_eq!(next, 100 + 2_000, "attempt {attempt}");
        }
    }

    #[test]
    fn no_retry_always_returns_none() {
        let schedule = NoRetry;
        let now = 0;
        assert_eq!(schedule.max_attempts(), 1);
        for attempt in 0..100 {
            assert!(schedule.next_attempt(attempt, now).is_none());
        }
    }

    #[test]
    fn deterministic_same_inputs_same_outputs() {
        let exp = ExponentialBackoff::default();
        for attempt in 0..20 {
            let a = exp.next_attempt(attempt, 5000);
            let b = exp.next_attempt(attempt, 5000);
            assert_eq!(a, b, "exponential attempt {attempt}: non-deterministic");
        }

        let linear = LinearBackoff::default();
        for attempt in 0..20 {
            let a = linear.next_attempt(attempt, 5000);
            let b = linear.next_attempt(attempt, 5000);
            assert_eq!(a, b, "linear attempt {attempt}: non-deterministic");
        }

        let fixed = FixedInterval::default();
        for attempt in 0..20 {
            let a = fixed.next_attempt(attempt, 5000);
            let b = fixed.next_attempt(attempt, 5000);
            assert_eq!(a, b, "fixed attempt {attempt}: non-deterministic");
        }

        let no = NoRetry;
        for attempt in 0..20 {
            let a = no.next_attempt(attempt, 5000);
            let b = no.next_attempt(attempt, 5000);
            assert_eq!(a, b, "no-retry attempt {attempt}: non-deterministic");
        }
    }
}
