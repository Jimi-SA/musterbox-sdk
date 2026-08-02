//! Transport-independent timer scheduler.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::error::{RuntimeError, RuntimeErrorCode};

/// Timer task identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimerId(pub u64);

/// A scheduled one-shot timer task.
#[derive(Debug, Clone)]
pub struct ScheduledTimer {
    pub id: TimerId,
    pub deadline_ms: u64,
    pub tag: String,
}

/// Timer execution outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimerAction {
    Execute(String),
    Cancel,
}

/// A bounded timer scheduler.
pub struct TimerScheduler {
    inner: Arc<TimerSchedulerInner>,
}

struct TimerSchedulerInner {
    timers: Mutex<BTreeMap<TimerId, ScheduledTimer>>,
    next_id: Mutex<u64>,
    max_timers: usize,
}

impl TimerScheduler {
    #[must_use]
    pub fn new(max_timers: usize) -> Self {
        Self {
            inner: Arc::new(TimerSchedulerInner {
                timers: Mutex::new(BTreeMap::new()),
                next_id: Mutex::new(1),
                max_timers,
            }),
        }
    }

    /// Schedule a one-shot timer. Returns the timer ID.
    pub fn schedule(
        &self,
        deadline_ms: u64,
        tag: impl Into<String>,
    ) -> Result<TimerId, RuntimeError> {
        let mut timers = self.inner.timers.lock().map_err(|e| {
            RuntimeError::new(
                RuntimeErrorCode::RuntimeInvariantViolation,
                format!("timer lock poisoned: {e}"),
            )
        })?;

        if timers.len() >= self.inner.max_timers {
            return Err(RuntimeError::new(
                RuntimeErrorCode::RuntimeInvariantViolation,
                "timer limit reached",
            ));
        }

        let id = {
            let mut next = self.inner.next_id.lock().map_err(|e| {
                RuntimeError::new(
                    RuntimeErrorCode::RuntimeInvariantViolation,
                    format!("id lock poisoned: {e}"),
                )
            })?;
            let id = TimerId(*next);
            *next += 1;
            id
        };

        timers.insert(
            id,
            ScheduledTimer {
                id,
                deadline_ms,
                tag: tag.into(),
            },
        );
        Ok(id)
    }

    /// Cancel a scheduled timer.
    pub fn cancel(&self, id: TimerId) -> Result<bool, RuntimeError> {
        let mut timers = self.inner.timers.lock().map_err(|e| {
            RuntimeError::new(
                RuntimeErrorCode::RuntimeInvariantViolation,
                format!("timer lock poisoned: {e}"),
            )
        })?;
        Ok(timers.remove(&id).is_some())
    }

    /// Execute all timers whose deadline has passed (at or before `now_ms`).
    /// Returns the tags of executed timers.
    pub fn execute_due(&self, now_ms: u64) -> Vec<String> {
        let mut timers = match self.inner.timers.lock() {
            Ok(t) => t,
            Err(_) => return Vec::new(),
        };

        let mut due: Vec<(TimerId, u64)> = timers
            .iter()
            .filter(|(_, t)| t.deadline_ms <= now_ms)
            .map(|(id, t)| (*id, t.deadline_ms))
            .collect();
        due.sort_by_key(|(_, deadline)| *deadline);

        let mut tags = Vec::new();
        for (id, _) in due {
            if let Some(timer) = timers.remove(&id) {
                tags.push(timer.tag);
            }
        }
        tags
    }

    /// Number of pending timers.
    #[must_use]
    pub fn pending_count(&self) -> usize {
        self.inner.timers.lock().map_or(0, |t| t.len())
    }

    /// Clear all timers.
    pub fn clear(&self) {
        if let Ok(mut t) = self.inner.timers.lock() {
            t.clear();
        }
    }
}

impl Clone for TimerScheduler {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_and_execute() {
        let s = TimerScheduler::new(10);
        let id = s.schedule(100, "task-1").unwrap();
        assert_eq!(s.pending_count(), 1);
        let executed = s.execute_due(100);
        assert_eq!(executed, vec!["task-1"]);
        assert_eq!(s.pending_count(), 0);
    }

    #[test]
    fn future_timers_not_executed() {
        let s = TimerScheduler::new(10);
        s.schedule(200, "task-1").unwrap();
        let executed = s.execute_due(100);
        assert!(executed.is_empty());
        assert_eq!(s.pending_count(), 1);
    }

    #[test]
    fn cancel_timer() {
        let s = TimerScheduler::new(10);
        let id = s.schedule(100, "task-1").unwrap();
        assert!(s.cancel(id).unwrap());
        assert_eq!(s.pending_count(), 0);
    }

    #[test]
    fn cancel_nonexistent_returns_false() {
        let s = TimerScheduler::new(10);
        assert!(!s.cancel(TimerId(999)).unwrap());
    }

    #[test]
    fn timer_limit() {
        let s = TimerScheduler::new(2);
        s.schedule(100, "a").unwrap();
        s.schedule(200, "b").unwrap();
        assert!(s.schedule(300, "c").is_err());
    }

    #[test]
    fn execute_multiple_due() {
        let s = TimerScheduler::new(10);
        s.schedule(50, "early").unwrap();
        s.schedule(100, "mid").unwrap();
        s.schedule(200, "late").unwrap();
        let executed = s.execute_due(100);
        assert_eq!(executed.len(), 2);
        assert!(executed.contains(&"early".to_string()));
        assert!(executed.contains(&"mid".to_string()));
        assert_eq!(s.pending_count(), 1);
    }

    #[test]
    fn clear() {
        let s = TimerScheduler::new(10);
        s.schedule(100, "a").unwrap();
        s.schedule(200, "b").unwrap();
        s.clear();
        assert_eq!(s.pending_count(), 0);
    }

    #[test]
    fn deterministic_ordering() {
        let s = TimerScheduler::new(10);
        s.schedule(200, "b").unwrap();
        s.schedule(100, "a").unwrap();
        let executed = s.execute_due(200);
        assert_eq!(executed, vec!["a", "b"]);
    }
}
