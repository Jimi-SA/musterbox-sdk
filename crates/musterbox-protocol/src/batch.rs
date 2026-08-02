use serde::{Deserialize, Serialize};

use crate::id::BatchId;
use crate::timestamp::ProtocolTimestamp;

/// A batch of events that can be submitted together.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventBatch<T> {
    /// Unique identifier for this batch.
    pub batch_id: BatchId,

    /// Timestamp when the batch was created.
    pub created_at: ProtocolTimestamp,

    /// Number of events in the batch.
    pub count: usize,

    /// Maximum allowed size of the batch.
    pub capacity: usize,

    /// Events in this batch.
    pub events: Vec<T>,
}

impl<T> EventBatch<T> {
    /// Creates a new batch with the given capacity.
    pub fn new(batch_id: BatchId, capacity: usize) -> Self {
        Self {
            batch_id,
            created_at: ProtocolTimestamp::now(),
            count: 0,
            capacity,
            events: Vec::with_capacity(capacity.min(256)),
        }
    }

    /// Pushes an event into the batch if capacity allows.
    pub fn push(&mut self, event: T) -> Result<(), T> {
        if self.count >= self.capacity {
            return Err(event);
        }
        self.events.push(event);
        self.count += 1;
        Ok(())
    }

    /// Returns true if the batch is full.
    pub fn is_full(&self) -> bool {
        self.count >= self.capacity
    }

    /// Returns true if the batch is empty.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Drains all events from the batch, resetting it.
    pub fn drain(&mut self) -> Vec<T> {
        self.count = 0;
        std::mem::take(&mut self.events)
    }
}

/// A group of events within a batch that share a common namespace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchGroup<T> {
    /// The namespace identifier.
    pub namespace: String,

    /// Events in this group.
    pub events: Vec<T>,

    /// Number of events in the group.
    pub count: usize,
}

impl<T> BatchGroup<T> {
    /// Creates a new batch group.
    pub fn new(namespace: impl Into<String>) -> Self {
        Self {
            namespace: namespace.into(),
            events: Vec::new(),
            count: 0,
        }
    }

    /// Adds an event to this group.
    pub fn add(&mut self, event: T) {
        self.events.push(event);
        self.count += 1;
    }

    /// Returns true if the group is empty.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// Maximum batch sizes for different contexts.
pub const MAX_BATCH_SIZE_DEFAULT: usize = 1024;
pub const MAX_BATCH_SIZE_HIGH_THROUGHPUT: usize = 4096;
pub const MAX_BATCH_SIZE_LOW_LATENCY: usize = 256;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_event_batch_new() {
        let batch = EventBatch::<String>::new(BatchId::new("batch-1").unwrap(), 100);
        assert_eq!(batch.capacity, 100);
        assert!(batch.is_empty());
        assert!(!batch.is_full());
    }

    #[test]
    fn test_event_batch_push() {
        let mut batch = EventBatch::new(BatchId::new("batch-1").unwrap(), 2);
        assert!(batch.push("event1".to_string()).is_ok());
        assert!(batch.push("event2".to_string()).is_ok());
        assert!(batch.is_full());
        assert!(batch.push("event3".to_string()).is_err());
    }

    #[test]
    fn test_event_batch_drain() {
        let mut batch = EventBatch::new(BatchId::new("batch-1").unwrap(), 10);
        batch.push("a".to_string()).unwrap();
        batch.push("b".to_string()).unwrap();

        let events = batch.drain();
        assert_eq!(events.len(), 2);
        assert!(batch.is_empty());
    }

    #[test]
    fn test_batch_group() {
        let mut group = BatchGroup::new("gameplay");
        group.add("event1");
        group.add("event2");
        assert_eq!(group.count, 2);
        assert!(!group.is_empty());
    }

    #[test]
    fn test_batch_group_empty() {
        let group: BatchGroup<String> = BatchGroup::new("test");
        assert!(group.is_empty());
    }

    #[test]
    fn test_batch_capacity_constants() {
        assert_eq!(MAX_BATCH_SIZE_DEFAULT, 1024);
        assert_eq!(MAX_BATCH_SIZE_HIGH_THROUGHPUT, 4096);
        assert_eq!(MAX_BATCH_SIZE_LOW_LATENCY, 256);
    }
}
