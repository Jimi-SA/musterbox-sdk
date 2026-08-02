//! Sequence number contracts.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Maximum safe sequence number (u64::MAX - 1 to reserve overflow sentinel).
pub const MAX_SEQUENCE: u64 = u64::MAX - 1;

/// Error for invalid sequence numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidSequence(pub String);

impl fmt::Display for InvalidSequence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid sequence: {}", self.0)
    }
}

impl std::error::Error for InvalidSequence {}

/// Sequence scope — identifies what a sequence number is scoped to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SequenceScope {
    /// Scoped to a session.
    Session,
    /// Scoped to a message stream.
    Stream,
    /// Scoped to a participant.
    Participant,
    /// Scoped to a match.
    Match,
}

impl fmt::Display for SequenceScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Session => write!(f, "session"),
            Self::Stream => write!(f, "stream"),
            Self::Participant => write!(f, "participant"),
            Self::Match => write!(f, "match"),
        }
    }
}

/// A scoped sequence number.
///
/// Sequence numbers are monotonically increasing within their declared scope.
/// They help detect missing messages and duplicates.
///
/// Sequence numbers are untrusted claims — the protocol validates format,
/// not server truth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SequenceNumber {
    /// The sequence value.
    pub value: u64,
    /// The scope this sequence belongs to.
    pub scope: SequenceScope,
}

impl SequenceNumber {
    /// Create a new sequence number.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidSequence`] if the value exceeds [`MAX_SEQUENCE`].
    pub fn new(value: u64, scope: SequenceScope) -> Result<Self, InvalidSequence> {
        if value > MAX_SEQUENCE {
            return Err(InvalidSequence(format!(
                "sequence value {value} exceeds maximum {MAX_SEQUENCE}"
            )));
        }
        Ok(Self { value, scope })
    }

    /// Create a zero sequence number (start of scope).
    #[must_use]
    pub fn zero(scope: SequenceScope) -> Self {
        Self { value: 0, scope }
    }

    /// Get the sequence value.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.value
    }

    /// Get the scope.
    #[must_use]
    pub const fn scope(self) -> SequenceScope {
        self.scope
    }

    /// Advance to the next sequence number.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidSequence`] if advancing would overflow.
    pub fn next(self) -> Result<Self, InvalidSequence> {
        Self::new(self.value + 1, self.scope)
    }
}

impl fmt::Display for SequenceNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.scope, self.value)
    }
}

/// Check if a sequence range is valid.
///
/// Returns `Ok(())` if `first <= last` and both are in the same scope.
///
/// # Errors
///
/// Returns [`InvalidSequence`] if the range is invalid.
pub fn validate_sequence_range(
    first: SequenceNumber,
    last: SequenceNumber,
) -> Result<(), InvalidSequence> {
    if first.scope != last.scope {
        return Err(InvalidSequence(
            "first and last sequence have different scopes".into(),
        ));
    }
    if first.value > last.value {
        return Err(InvalidSequence(format!(
            "first sequence {} > last sequence {}",
            first.value, last.value
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_sequence() {
        let s = SequenceNumber::zero(SequenceScope::Session);
        assert_eq!(s.value(), 0);
        assert_eq!(s.scope(), SequenceScope::Session);
    }

    #[test]
    fn valid_sequence() {
        let s = SequenceNumber::new(42, SequenceScope::Stream).unwrap();
        assert_eq!(s.value(), 42);
    }

    #[test]
    fn overflow_fails() {
        assert!(SequenceNumber::new(u64::MAX, SequenceScope::Session).is_err());
    }

    #[test]
    fn max_boundary() {
        let s = SequenceNumber::new(MAX_SEQUENCE, SequenceScope::Session).unwrap();
        assert_eq!(s.value(), MAX_SEQUENCE);
    }

    #[test]
    fn next_sequence() {
        let s = SequenceNumber::new(5, SequenceScope::Match).unwrap();
        let next = s.next().unwrap();
        assert_eq!(next.value(), 6);
    }

    #[test]
    fn next_overflow_fails() {
        let s = SequenceNumber::new(MAX_SEQUENCE, SequenceScope::Session);
        assert!(s.unwrap().next().is_err());
    }

    #[test]
    fn display() {
        let s = SequenceNumber::new(10, SequenceScope::Stream).unwrap();
        assert_eq!(format!("{s}"), "stream:10");
    }

    #[test]
    fn range_valid() {
        let first = SequenceNumber::new(1, SequenceScope::Session).unwrap();
        let last = SequenceNumber::new(5, SequenceScope::Session).unwrap();
        assert!(validate_sequence_range(first, last).is_ok());
    }

    #[test]
    fn range_same_value() {
        let s = SequenceNumber::new(3, SequenceScope::Session).unwrap();
        assert!(validate_sequence_range(s, s).is_ok());
    }

    #[test]
    fn range_inverted() {
        let first = SequenceNumber::new(5, SequenceScope::Session).unwrap();
        let last = SequenceNumber::new(1, SequenceScope::Session).unwrap();
        assert!(validate_sequence_range(first, last).is_err());
    }

    #[test]
    fn range_different_scope() {
        let first = SequenceNumber::new(1, SequenceScope::Session).unwrap();
        let last = SequenceNumber::new(5, SequenceScope::Stream).unwrap();
        assert!(validate_sequence_range(first, last).is_err());
    }

    #[test]
    fn serialization_roundtrip() {
        let s = SequenceNumber::new(42, SequenceScope::Participant).unwrap();
        let json = serde_json::to_string(&s).unwrap();
        let parsed: SequenceNumber = serde_json::from_str(&json).unwrap();
        assert_eq!(s, parsed);
    }

    #[test]
    fn ordering() {
        let s1 = SequenceNumber::new(1, SequenceScope::Session).unwrap();
        let s2 = SequenceNumber::new(2, SequenceScope::Session).unwrap();
        assert!(s1 < s2);
    }
}
