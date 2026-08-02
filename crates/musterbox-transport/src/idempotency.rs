use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::{TransportError, TransportErrorCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IdempotencyKey(Uuid);

impl IdempotencyKey {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub const fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    pub fn as_uuid(&self) -> &Uuid {
        &self.0
    }

    pub fn to_string(&self) -> String {
        self.0.to_string()
    }
}

impl Default for IdempotencyKey {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for IdempotencyKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug)]
pub struct IdempotencyTracker {
    keys: Mutex<HashMap<String, IdempotencyKey>>,
}

impl IdempotencyTracker {
    pub fn new() -> Self {
        Self {
            keys: Mutex::new(HashMap::new()),
        }
    }

    pub fn get_or_create_key(&self, operation: &str) -> IdempotencyKey {
        let mut keys = lock_or_poison(self.keys.lock());
        if let Some(existing) = keys.get(operation) {
            return *existing;
        }
        let key = IdempotencyKey::new();
        keys.insert(operation.to_string(), key);
        key
    }

    pub fn get_key(&self, operation: &str) -> Option<IdempotencyKey> {
        let keys = lock_or_poison(self.keys.lock());
        keys.get(operation).copied()
    }

    pub fn remove_key(&self, operation: &str) {
        let mut keys = lock_or_poison(self.keys.lock());
        keys.remove(operation);
    }

    pub fn clear(&self) {
        let mut keys = lock_or_poison(self.keys.lock());
        keys.clear();
    }

    pub fn len(&self) -> usize {
        let keys = lock_or_poison(self.keys.lock());
        keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

fn lock_or_poison<T>(result: Result<T, std::sync::PoisonError<T>>) -> T {
    result.unwrap_or_else(|e| e.into_inner())
}

impl Default for IdempotencyTracker {
    fn default() -> Self {
        Self::new()
    }
}

pub fn validate_idempotency_key(key: &IdempotencyKey) -> Result<(), TransportError> {
    let uuid = key.as_uuid();
    if uuid.get_version() != Some(uuid::Version::Random) {
        return Err(TransportError::new(
            TransportErrorCode::InvalidIdempotencyKey,
            "Idempotency key must be a UUIDv4",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_unique_keys() {
        let a = IdempotencyKey::new();
        let b = IdempotencyKey::new();
        assert_ne!(a, b);
    }

    #[test]
    fn tracker_reuses_key_for_same_operation() {
        let tracker = IdempotencyTracker::new();
        let a = tracker.get_or_create_key("session-open");
        let b = tracker.get_or_create_key("session-open");
        assert_eq!(a, b);
    }

    #[test]
    fn tracker_different_keys_for_different_operations() {
        let tracker = IdempotencyTracker::new();
        let a = tracker.get_or_create_key("session-open");
        let b = tracker.get_or_create_key("token-refresh");
        assert_ne!(a, b);
    }

    #[test]
    fn tracker_remove_key() {
        let tracker = IdempotencyTracker::new();
        let key = tracker.get_or_create_key("test");
        assert_eq!(tracker.get_key("test"), Some(key));
        tracker.remove_key("test");
        assert_eq!(tracker.get_key("test"), None);
    }

    #[test]
    fn tracker_clear() {
        let tracker = IdempotencyTracker::new();
        tracker.get_or_create_key("a");
        tracker.get_or_create_key("b");
        assert_eq!(tracker.len(), 2);
        tracker.clear();
        assert_eq!(tracker.len(), 0);
    }

    #[test]
    fn validates_valid_key() {
        let key = IdempotencyKey::new();
        assert!(validate_idempotency_key(&key).is_ok());
    }
}
