use std::time::Duration;

use rand::Rng;

use crate::error::{Retryability, TransportError, TransportErrorCode};

#[derive(Debug, Clone)]
pub struct RetryPolicy {
    pub max_attempts: u32,
    pub base_delay: Duration,
    pub max_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            base_delay: Duration::from_millis(200),
            max_delay: Duration::from_secs(10),
        }
    }
}

impl RetryPolicy {
    pub const fn new(max_attempts: u32, base_delay: Duration, max_delay: Duration) -> Self {
        Self {
            max_attempts,
            base_delay,
            max_delay,
        }
    }

    pub fn from_config(config: &musterbox_config::TransportConfig) -> Self {
        Self {
            max_attempts: std::cmp::max(1, config.max_retry_attempts),
            base_delay: Duration::from_millis(config.retry_base_delay_ms),
            max_delay: Duration::from_millis(config.retry_max_delay_ms),
        }
    }

    pub fn delay_for_attempt(&self, attempt: u32) -> Duration {
        let exponent = std::cmp::min(attempt, 10);
        let base_ms = self.base_delay.as_millis() as u64;
        let exp = if exponent >= 63 {
            u64::MAX
        } else {
            1u64 << exponent
        };
        let exponential_ms = base_ms.saturating_mul(exp);
        let max_ms = self.max_delay.as_millis() as u64;
        let clamped_ms = std::cmp::min(exponential_ms, max_ms);

        let jitter = rand::thread_rng().gen_range(0..=clamped_ms.saturating_div(2));
        Duration::from_millis(clamped_ms + jitter)
    }

    pub fn retry_decision(&self, error: TransportError) -> RetryDecision {
        let retryable = error.retryable;
        match retryable {
            Retryability::DoNotRetry => RetryDecision::DoNotRetry(error),
            Retryability::RetryAfterDelay(delay) => RetryDecision::RetryAfterDelay(delay),
            Retryability::SafeToRetry => RetryDecision::RetryAfterDelay(Duration::ZERO),
        }
    }
}

#[derive(Debug)]
pub enum RetryDecision {
    RetryAfterDelay(Duration),
    DoNotRetry(TransportError),
}

#[derive(Debug)]
pub struct RetryState {
    policy: RetryPolicy,
    attempt: u32,
    last_error: Option<TransportError>,
}

impl RetryState {
    pub fn new(policy: RetryPolicy) -> Self {
        Self {
            policy,
            attempt: 0,
            last_error: None,
        }
    }

    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    pub fn last_error(&self) -> Option<&TransportError> {
        self.last_error.as_ref()
    }

    pub fn should_retry(&self) -> bool {
        self.attempt < self.policy.max_attempts
    }

    pub fn record_attempt(&mut self) {
        self.attempt += 1;
    }

    pub fn record_error(&mut self, error: TransportError) {
        self.last_error = Some(error);
    }

    pub fn next_delay(&self) -> Duration {
        if self.attempt == 0 {
            Duration::ZERO
        } else {
            self.policy.delay_for_attempt(self.attempt - 1)
        }
    }

    pub fn evaluate(&mut self, error: TransportError) -> RetryDecision {
        self.record_error(error);
        self.record_attempt();

        if self.attempt >= self.policy.max_attempts {
            let last = self.last_error.take().unwrap_or_else(|| {
                TransportError::new(TransportErrorCode::RetryExhausted, "retry exhausted")
            });
            return RetryDecision::DoNotRetry(
                TransportError::new(
                    last.code,
                    format!(
                        "retry exhausted after {} attempts: {}",
                        self.attempt, last.message
                    ),
                )
                .with_correlation(last.correlation_id.unwrap_or_default()),
            );
        }

        let last = self.last_error.take().unwrap_or_else(|| {
            TransportError::new(
                TransportErrorCode::RetryExhausted,
                "no prior error recorded",
            )
        });
        self.policy.retry_decision(last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exponential_backoff_increases() {
        let policy = RetryPolicy::new(5, Duration::from_millis(100), Duration::from_secs(5));
        let d1 = policy.delay_for_attempt(0);
        let d2 = policy.delay_for_attempt(1);
        assert!(d2 >= d1);
    }

    #[test]
    fn delay_capped_at_max() {
        let policy = RetryPolicy::new(5, Duration::from_secs(1), Duration::from_millis(500));
        let delay = policy.delay_for_attempt(10);
        assert!(delay >= Duration::from_millis(500));
    }

    #[test]
    fn state_tracks_attempts() {
        let policy = RetryPolicy::new(3, Duration::from_millis(10), Duration::from_millis(100));
        let mut state = RetryState::new(policy);
        assert_eq!(state.attempt(), 0);
        assert!(state.should_retry());

        state.record_attempt();
        assert_eq!(state.attempt(), 1);
        assert!(state.should_retry());

        state.record_attempt();
        assert_eq!(state.attempt(), 2);
        assert!(state.should_retry());

        state.record_attempt();
        assert_eq!(state.attempt(), 3);
        assert!(!state.should_retry());
    }

    #[test]
    fn evaluate_do_not_retry() {
        let policy = RetryPolicy::new(3, Duration::from_millis(10), Duration::from_millis(100));
        let mut state = RetryState::new(policy);
        let err = TransportError::new(TransportErrorCode::AuthenticationRequired, "unauthorized");
        match state.evaluate(err) {
            RetryDecision::DoNotRetry(e) => {
                assert_eq!(e.code, TransportErrorCode::AuthenticationRequired);
            }
            RetryDecision::RetryAfterDelay(d) => {
                panic!("expected DoNotRetry, got RetryAfterDelay({:?})", d);
            }
        }
    }

    #[test]
    fn evaluate_retry_then_exhausted() {
        let policy = RetryPolicy::new(2, Duration::from_millis(10), Duration::from_millis(100));
        let mut state = RetryState::new(policy);
        let err = TransportError::new(TransportErrorCode::RequestTimeout, "timeout");
        match state.evaluate(err) {
            RetryDecision::RetryAfterDelay(_) => {}
            RetryDecision::DoNotRetry(e) => {
                panic!(
                    "expected RetryAfterDelay on first attempt, got DoNotRetry({})",
                    e.code_str()
                );
            }
        }
        let err2 = TransportError::new(TransportErrorCode::RequestTimeout, "timeout again");

        match state.evaluate(err2) {
            RetryDecision::DoNotRetry(e) => {
                assert_eq!(e.code, TransportErrorCode::RequestTimeout);
            }
            RetryDecision::RetryAfterDelay(d) => {
                panic!(
                    "expected DoNotRetry (exhausted), got RetryAfterDelay({:?})",
                    d
                );
            }
        }
    }
}
