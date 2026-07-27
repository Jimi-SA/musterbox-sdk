//! # musterbox-testkit
//!
//! The test kit crate of the `MusterBox` cross-engine SDK.
//!
//! ## Responsibility
//!
//! This crate provides:
//!
//! - Mock transport implementations
//! - Fake server stubs
//! - Deterministic session helpers
//! - Failure simulation
//! - Contract fixtures
//! - Engine integration testing utilities
//!
//! ## Current status
//!
//! Only a trivial deterministic test helper is provided in Step 1.

/// A deterministic ID generator for tests.
///
/// Produces sequential IDs to make test assertions reliable.
pub struct DeterministicIdGen {
    counter: u64,
    prefix: String,
}

impl DeterministicIdGen {
    /// Create a new ID generator with the given prefix.
    #[must_use]
    pub fn new(prefix: &str) -> Self {
        Self {
            counter: 0,
            prefix: prefix.to_string(),
        }
    }

    /// Generate the next ID.
    pub fn next_id(&mut self) -> String {
        self.counter += 1;
        format!("{}-{:-06}", self.prefix, self.counter)
    }

    /// Reset the counter.
    pub const fn reset(&mut self) {
        self.counter = 0;
    }

    /// Return the current count.
    #[must_use]
    pub const fn count(&self) -> u64 {
        self.counter
    }
}

/// A helper for asserting deterministic outcomes in tests.
pub struct DeterministicAssert;

impl DeterministicAssert {
    /// Assert two values are equal and provide a clear test message.
    ///
    /// # Panics
    ///
    /// Panics if `actual` is not equal to `expected`.
    pub fn assert_eq<T: PartialEq + std::fmt::Debug>(actual: &T, expected: &T, label: &str) {
        assert_eq!(actual, expected, "Deterministic assertion failed: {label}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_id_gen_produces_sequential_ids() {
        let mut id_gen = DeterministicIdGen::new("test");
        assert_eq!(id_gen.next_id(), "test-000001");
        assert_eq!(id_gen.next_id(), "test-000002");
        assert_eq!(id_gen.next_id(), "test-000003");
        assert_eq!(id_gen.count(), 3);
    }

    #[test]
    fn deterministic_id_gen_reset() {
        let mut id_gen = DeterministicIdGen::new("test");
        id_gen.next_id();
        id_gen.next_id();
        id_gen.reset();
        assert_eq!(id_gen.count(), 0);
        assert_eq!(id_gen.next_id(), "test-000001");
    }

    #[test]
    fn deterministic_assert_eq_passes() {
        DeterministicAssert::assert_eq(&42, &42, "answer");
    }

    #[test]
    #[should_panic(expected = "Deterministic assertion failed")]
    fn deterministic_assert_eq_fails() {
        DeterministicAssert::assert_eq(&42, &43, "answer");
    }
}
