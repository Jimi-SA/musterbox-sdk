//! Bounded multi-producer command queue.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};

use crate::error::{RuntimeError, RuntimeErrorCode};

/// Outcome of a command submission attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubmitResult {
    Accepted,
    QueueFull,
    RuntimeNotRunning,
    RuntimeStopping,
    InvalidCommand(String),
}

/// A bounded, thread-safe command queue.
pub struct CommandQueue {
    inner: Arc<CommandQueueInner>,
}

struct CommandQueueInner {
    queue: Mutex<VecDeque<QueuedCommand>>,
    capacity: usize,
    not_empty: Condvar,
    not_full: Condvar,
    submitted_count: Mutex<u64>,
    rejected_count: Mutex<u64>,
}

/// A command in the queue with metadata.
#[derive(Debug, Clone)]
pub struct QueuedCommand {
    pub payload: String,
    pub submitted_at_ms: u64,
}

impl CommandQueue {
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Arc::new(CommandQueueInner {
                queue: Mutex::new(VecDeque::with_capacity(capacity)),
                capacity,
                not_empty: Condvar::new(),
                not_full: Condvar::new(),
                submitted_count: Mutex::new(0),
                rejected_count: Mutex::new(0),
            }),
        }
    }

    /// Try to submit a command without blocking.
    pub fn try_submit(&self, payload: String, now_ms: u64) -> Result<SubmitResult, RuntimeError> {
        let mut queue = self.inner.queue.lock().map_err(|e| {
            RuntimeError::new(
                RuntimeErrorCode::RuntimeInvariantViolation,
                format!("queue lock poisoned: {e}"),
            )
        })?;

        if queue.len() >= self.inner.capacity {
            *self.inner.rejected_count.lock().map_err(|e| {
                RuntimeError::new(
                    RuntimeErrorCode::RuntimeInvariantViolation,
                    format!("counter lock poisoned: {e}"),
                )
            })? += 1;
            return Ok(SubmitResult::QueueFull);
        }

        queue.push_back(QueuedCommand {
            payload,
            submitted_at_ms: now_ms,
        });
        *self.inner.submitted_count.lock().map_err(|e| {
            RuntimeError::new(
                RuntimeErrorCode::RuntimeInvariantViolation,
                format!("counter lock poisoned: {e}"),
            )
        })? += 1;
        self.inner.not_empty.notify_one();
        Ok(SubmitResult::Accepted)
    }

    /// Try to dequeue one command without blocking.
    pub fn try_poll(&self) -> Option<QueuedCommand> {
        let mut queue = self.inner.queue.lock().ok()?;
        let cmd = queue.pop_front();
        if cmd.is_some() {
            self.inner.not_full.notify_one();
        }
        cmd
    }

    /// Current queue depth.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.inner.queue.lock().map_or(0, |q| q.len())
    }

    /// Queue capacity.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.inner.capacity
    }

    /// Remaining capacity.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.inner.capacity.saturating_sub(self.depth())
    }

    /// Total commands submitted.
    #[must_use]
    pub fn total_submitted(&self) -> u64 {
        self.inner.submitted_count.lock().map_or(0, |c| *c)
    }

    /// Total commands rejected.
    #[must_use]
    pub fn total_rejected(&self) -> u64 {
        self.inner.rejected_count.lock().map_or(0, |c| *c)
    }

    /// Oldest command age in milliseconds.
    pub fn oldest_age_ms(&self, now_ms: u64) -> Option<u64> {
        let queue = self.inner.queue.lock().ok()?;
        queue
            .front()
            .map(|cmd| now_ms.saturating_sub(cmd.submitted_at_ms))
    }

    /// Drain all commands.
    pub fn drain(&self) -> Vec<QueuedCommand> {
        self.inner
            .queue
            .lock()
            .map_or_else(|_| Vec::new(), |mut q| q.drain(..).collect())
    }

    /// Clear the queue.
    pub fn clear(&self) {
        if let Ok(mut q) = self.inner.queue.lock() {
            q.clear();
        }
    }
}

impl Clone for CommandQueue {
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
    fn queue_starts_empty() {
        let q = CommandQueue::new(10);
        assert_eq!(q.depth(), 0);
        assert_eq!(q.capacity(), 10);
        assert_eq!(q.remaining(), 10);
    }

    #[test]
    fn submit_and_poll_fifo() {
        let q = CommandQueue::new(10);
        assert!(matches!(
            q.try_submit("a".into(), 0),
            Ok(SubmitResult::Accepted)
        ));
        assert!(matches!(
            q.try_submit("b".into(), 1),
            Ok(SubmitResult::Accepted)
        ));
        assert_eq!(q.try_poll().map(|c| c.payload), Some("a".into()));
        assert_eq!(q.try_poll().map(|c| c.payload), Some("b".into()));
        assert!(q.try_poll().is_none());
    }

    #[test]
    fn queue_full_returns_error() {
        let q = CommandQueue::new(2);
        q.try_submit("a".into(), 0).unwrap();
        q.try_submit("b".into(), 0).unwrap();
        assert!(matches!(
            q.try_submit("c".into(), 0),
            Ok(SubmitResult::QueueFull)
        ));
        assert_eq!(q.total_rejected(), 1);
    }

    #[test]
    fn drain_clears_queue() {
        let q = CommandQueue::new(10);
        q.try_submit("a".into(), 0).unwrap();
        q.try_submit("b".into(), 0).unwrap();
        let drained = q.drain();
        assert_eq!(drained.len(), 2);
        assert_eq!(q.depth(), 0);
    }

    #[test]
    fn clear_clears_queue() {
        let q = CommandQueue::new(10);
        q.try_submit("a".into(), 0).unwrap();
        q.clear();
        assert_eq!(q.depth(), 0);
    }

    #[test]
    fn oldest_age() {
        let q = CommandQueue::new(10);
        assert!(q.oldest_age_ms(100).is_none());
        q.try_submit("a".into(), 90).unwrap();
        assert_eq!(q.oldest_age_ms(100), Some(10));
    }

    #[test]
    fn clone_shares_state() {
        let q1 = CommandQueue::new(10);
        let q2 = q1.clone();
        q1.try_submit("a".into(), 0).unwrap();
        assert_eq!(q2.depth(), 1);
    }

    #[test]
    fn multi_producer() {
        let q = CommandQueue::new(100);
        let handles: Vec<_> = (0..4)
            .map(|i| {
                let q = q.clone();
                std::thread::spawn(move || {
                    for j in 0..25 {
                        q.try_submit(format!("cmd-{i}-{j}"), j as u64).unwrap();
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(q.total_submitted(), 100);
        assert_eq!(q.depth(), 100);
    }
}
