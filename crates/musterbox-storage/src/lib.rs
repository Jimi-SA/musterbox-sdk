//! # musterbox-storage
//!
//! The storage crate of the `MusterBox` cross-engine SDK.
//!
//! ## Responsibility
//!
//! This crate defines traits for:
//!
//! - Local event buffering
//! - Session persistence
//! - Platform storage abstraction
//! - Secure-token storage abstraction
//!
//! ## Current status
//!
//! Only storage traits are defined. No concrete implementations exist yet.
//! Filesystem, `SQLite`, browser, Android, iOS Keychain, and Windows credential
//! storage will be implemented in later steps.

/// Trait for buffering events locally before they are sent to the backend.
///
/// Implementations may use files, databases, or in-memory stores depending
/// on the platform. The buffer must survive SDK restarts for offline resilience.
pub trait EventBuffer {
    /// The error type for buffer operations.
    type Error: std::error::Error;

    /// Append an event to the buffer.
    ///
    /// # Errors
    ///
    /// Returns an error if the event cannot be persisted.
    fn append(&mut self, event: &[u8]) -> Result<(), Self::Error>;

    /// Drain all buffered events (FIFO order).
    ///
    /// # Errors
    ///
    /// Returns an error if the buffer cannot be read or cleared.
    fn drain(&mut self) -> Result<Vec<Vec<u8>>, Self::Error>;

    /// Return the number of buffered events.
    fn len(&self) -> usize;

    /// Returns true if the buffer is empty.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Trait for persisting SDK session state across restarts.
pub trait SessionStore {
    /// The error type for session operations.
    type Error: std::error::Error;

    /// Save session state.
    ///
    /// # Errors
    ///
    /// Returns an error if the state cannot be persisted.
    fn save(&mut self, session_id: &str, state: &[u8]) -> Result<(), Self::Error>;

    /// Load session state.
    ///
    /// # Errors
    ///
    /// Returns an error if the store cannot be read.
    fn load(&self, session_id: &str) -> Result<Option<Vec<u8>>, Self::Error>;

    /// Remove session state.
    ///
    /// # Errors
    ///
    /// Returns an error if the state cannot be removed.
    fn remove(&mut self, session_id: &str) -> Result<(), Self::Error>;
}

/// Trait for secure token storage (platform-specific).
pub trait SecureTokenStore {
    /// The error type for token operations.
    type Error: std::error::Error;

    /// Store a token securely.
    ///
    /// # Errors
    ///
    /// Returns an error if the token cannot be stored.
    fn store_token(&mut self, key: &str, token: &[u8]) -> Result<(), Self::Error>;

    /// Retrieve a token.
    ///
    /// # Errors
    ///
    /// Returns an error if the store cannot be read.
    fn get_token(&self, key: &str) -> Result<Option<Vec<u8>>, Self::Error>;

    /// Delete a token.
    ///
    /// # Errors
    ///
    /// Returns an error if the token cannot be deleted.
    fn delete_token(&mut self, key: &str) -> Result<(), Self::Error>;
}

/// In-memory event buffer for testing.
pub struct InMemoryBuffer {
    events: Vec<Vec<u8>>,
}

impl InMemoryBuffer {
    /// Create a new empty buffer.
    #[must_use]
    pub const fn new() -> Self {
        Self { events: Vec::new() }
    }
}

impl Default for InMemoryBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBuffer for InMemoryBuffer {
    type Error = std::convert::Infallible;

    fn append(&mut self, event: &[u8]) -> Result<(), Self::Error> {
        self.events.push(event.to_vec());
        Ok(())
    }

    fn drain(&mut self) -> Result<Vec<Vec<u8>>, Self::Error> {
        Ok(std::mem::take(&mut self.events))
    }

    fn len(&self) -> usize {
        self.events.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_buffer_starts_empty() {
        let buf = InMemoryBuffer::new();
        assert!(buf.is_empty());
        assert_eq!(buf.len(), 0);
    }

    #[test]
    fn in_memory_buffer_append_and_drain() {
        let mut buf = InMemoryBuffer::new();
        buf.append(b"event1").unwrap();
        buf.append(b"event2").unwrap();
        assert_eq!(buf.len(), 2);

        let drained = buf.drain().unwrap();
        assert_eq!(drained.len(), 2);
        assert_eq!(drained[0], b"event1");
        assert_eq!(drained[1], b"event2");
        assert!(buf.is_empty());
    }
}
