//! Bounded event queue with delivery priority classes.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::error::{RuntimeErrorCode, RuntimeError};

/// Event delivery importance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeliveryClass {
    /// Must not be silently dropped.
    Critical,
    /// Should normally be preserved.
    Operational,
    /// May be coalesced or dropped when overloaded.
    Diagnostic,
}

/// A validated event in the queue.
#[derive(Debug, Clone)]
pub struct QueuedEvent {
    pub payload: String,
    pub delivery_class: DeliveryClass,
    pub emitted_at_ms: u64,
}

/// A bounded, thread-safe event queue.
pub struct EventQueue {
    inner: Arc<EventQueueInner>,
}

struct EventQueueInner {
    critical: Mutex<VecDeque<QueuedEvent>>,
    operational: Mutex<VecDeque<QueuedEvent>>,
    diagnostic: Mutex<VecDeque<QueuedEvent>>,
    capacity: usize,
    total_capacity: usize,
    dropped_diagnostic: Mutex<u64>,
    coalesced_diagnostic: Mutex<u64>,
}

impl EventQueue {
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Arc::new(EventQueueInner {
                critical: Mutex::new(VecDeque::new()),
                operational: Mutex::new(VecDeque::new()),
                diagnostic: Mutex::new(VecDeque::new()),
                capacity,
                total_capacity: capacity,
                dropped_diagnostic: Mutex::new(0),
                coalesced_diagnostic: Mutex::new(0),
            }),
        }
    }

    /// Push an event into the queue.
    pub fn push(
        &self,
        event: QueuedEvent,
    ) -> Result<(), RuntimeError> {
        match event.delivery_class {
            DeliveryClass::Critical => {
                let mut q = self.inner.critical.lock().map_err(|e| {
                    RuntimeError::new(
                        RuntimeErrorCode::RuntimeInvariantViolation,
                        format!("critical queue lock poisoned: {e}"),
                    )
                })?;
                q.push_back(event);
                Ok(())
            }
            DeliveryClass::Operational => {
                let total = self.total_depth();
                if total >= self.inner.total_capacity {
                    // Operational events are dropped when full
                    return Ok(());
                }
                let mut q = self.inner.operational.lock().map_err(|e| {
                    RuntimeError::new(
                        RuntimeErrorCode::RuntimeInvariantViolation,
                        format!("operational queue lock poisoned: {e}"),
                    )
                })?;
                q.push_back(event);
                Ok(())
            }
            DeliveryClass::Diagnostic => {
                let total = self.total_depth();
                if total >= self.inner.total_capacity {
                    *self.inner.dropped_diagnostic.lock().map_err(|e| {
                        RuntimeError::new(
                            RuntimeErrorCode::RuntimeInvariantViolation,
                            format!("diagnostic counter lock poisoned: {e}"),
                        )
                    })? += 1;
                    return Ok(());
                }
                let mut q = self.inner.diagnostic.lock().map_err(|e| {
                    RuntimeError::new(
                        RuntimeErrorCode::RuntimeInvariantViolation,
                        format!("diagnostic queue lock poisoned: {e}"),
                    )
                })?;
                q.push_back(event);
                Ok(())
            }
        }
    }

    /// Poll one event (priority: critical > operational > diagnostic).
    pub fn poll_one(&self) -> Option<QueuedEvent> {
        if let Some(e) = self.inner.critical.lock().ok()?.pop_front() {
            return Some(e);
        }
        if let Some(e) = self.inner.operational.lock().ok()?.pop_front() {
            return Some(e);
        }
        self.inner.diagnostic.lock().ok()?.pop_front()
    }

    /// Poll up to `maximum` events.
    pub fn poll_many(&self, maximum: usize) -> Vec<QueuedEvent> {
        let mut result = Vec::with_capacity(maximum);
        for _ in 0..maximum {
            match self.poll_one() {
                Some(e) => result.push(e),
                None => break,
            }
        }
        result
    }

    /// Total depth across all queues.
    #[must_use]
    pub fn total_depth(&self) -> usize {
        let c = self.inner.critical.lock().map_or(0, |q| q.len());
        let o = self.inner.operational.lock().map_or(0, |q| q.len());
        let d = self.inner.diagnostic.lock().map_or(0, |q| q.len());
        c + o + d
    }

    /// Total capacity.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.inner.capacity
    }

    /// Remaining capacity.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.inner.total_capacity.saturating_sub(self.total_depth())
    }

    /// Depth by class.
    pub fn depth_by_class(&self) -> (usize, usize, usize) {
        let c = self.inner.critical.lock().map_or(0, |q| q.len());
        let o = self.inner.operational.lock().map_or(0, |q| q.len());
        let d = self.inner.diagnostic.lock().map_or(0, |q| q.len());
        (c, o, d)
    }

    /// Total dropped diagnostic events.
    #[must_use]
    pub fn dropped_diagnostic(&self) -> u64 {
        self.inner.dropped_diagnostic.lock().map_or(0, |c| *c)
    }

    /// Clear all queues.
    pub fn clear(&self) {
        if let Ok(mut q) = self.inner.critical.lock() {
            q.clear();
        }
        if let Ok(mut q) = self.inner.operational.lock() {
            q.clear();
        }
        if let Ok(mut q) = self.inner.diagnostic.lock() {
            q.clear();
        }
    }
}

impl Clone for EventQueue {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn critical_event(payload: &str) -> QueuedEvent {
        QueuedEvent {
            payload: payload.to_string(),
            delivery_class: DeliveryClass::Critical,
            emitted_at_ms: 0,
        }
    }

    fn operational_event(payload: &str) -> QueuedEvent {
        QueuedEvent {
            payload: payload.to_string(),
            delivery_class: DeliveryClass::Operational,
            emitted_at_ms: 0,
        }
    }

    fn diagnostic_event(payload: &str) -> QueuedEvent {
        QueuedEvent {
            payload: payload.to_string(),
            delivery_class: DeliveryClass::Diagnostic,
            emitted_at_ms: 0,
        }
    }

    #[test]
    fn queue_starts_empty() {
        let q = EventQueue::new(10);
        assert_eq!(q.total_depth(), 0);
        assert_eq!(q.capacity(), 10);
        assert_eq!(q.remaining(), 10);
    }

    #[test]
    fn poll_returns_critical_first() {
        let q = EventQueue::new(10);
        q.push(diagnostic_event("d")).unwrap();
        q.push(operational_event("o")).unwrap();
        q.push(critical_event("c")).unwrap();
        assert_eq!(q.poll_one().unwrap().payload, "c");
        assert_eq!(q.poll_one().unwrap().payload, "o");
        assert_eq!(q.poll_one().unwrap().payload, "d");
    }

    #[test]
    fn critical_never_dropped() {
        let q = EventQueue::new(3);
        q.push(critical_event("c1")).unwrap();
        q.push(critical_event("c2")).unwrap();
        q.push(critical_event("c3")).unwrap();
        // Queue full for non-critical, but critical always accepted
        q.push(critical_event("c4")).unwrap();
        assert_eq!(q.total_depth(), 4);
    }

    #[test]
    fn diagnostic_dropped_when_full() {
        let q = EventQueue::new(2);
        q.push(operational_event("o1")).unwrap();
        q.push(operational_event("o2")).unwrap();
        q.push(diagnostic_event("d1")).unwrap(); // dropped
        assert_eq!(q.dropped_diagnostic(), 1);
        assert_eq!(q.total_depth(), 2);
    }

    #[test]
    fn poll_many() {
        let q = EventQueue::new(10);
        for i in 0..5 {
            q.push(operational_event(&format!("e{i}"))).unwrap();
        }
        let events = q.poll_many(3);
        assert_eq!(events.len(), 3);
        assert_eq!(q.total_depth(), 2);
    }

    #[test]
    fn poll_many_empty() {
        let q = EventQueue::new(10);
        let events = q.poll_many(5);
        assert!(events.is_empty());
    }

    #[test]
    fn clear() {
        let q = EventQueue::new(10);
        q.push(critical_event("c")).unwrap();
        q.push(operational_event("o")).unwrap();
        q.push(diagnostic_event("d")).unwrap();
        q.clear();
        assert_eq!(q.total_depth(), 0);
    }

    #[test]
    fn depth_by_class() {
        let q = EventQueue::new(10);
        q.push(critical_event("c")).unwrap();
        q.push(operational_event("o")).unwrap();
        q.push(diagnostic_event("d")).unwrap();
        let (c, o, d) = q.depth_by_class();
        assert_eq!((c, o, d), (1, 1, 1));
    }

    #[test]
    fn clone_shares_state() {
        let q1 = EventQueue::new(10);
        let q2 = q1.clone();
        q1.push(critical_event("c")).unwrap();
        assert_eq!(q2.total_depth(), 1);
    }
}
