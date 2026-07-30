//! Event state transition enforcement for the durable event journal.
//!
//! Defines the allowed state machine transitions and provides predicates
//! for querying transition validity, claimability, and retention eligibility.

use crate::error::StorageError;
use crate::model::StoredEventState;

/// Validates whether a state transition is allowed.
///
/// Returns `Ok(())` if the transition is valid, or `Err(StorageError::InvalidTransition)`
/// if the source and target states do not form a valid pair.
pub fn validate_transition(
    from: StoredEventState,
    to: StoredEventState,
) -> Result<(), StorageError> {
    if is_valid_transition(from, to) {
        Ok(())
    } else {
        Err(StorageError::invalid_transition(format!(
            "{from:?} -> {to:?}"
        )))
    }
}

/// Check if a transition is valid without constructing an error.
#[must_use]
pub fn is_valid_transition(from: StoredEventState, to: StoredEventState) -> bool {
    matches!(
        (from, to),
        (StoredEventState::Pending, StoredEventState::Claimed)
            | (StoredEventState::Pending, StoredEventState::DeadLetter)
            | (StoredEventState::Pending, StoredEventState::Discarded)
            | (StoredEventState::Claimed, StoredEventState::Pending)
            | (StoredEventState::Claimed, StoredEventState::Acknowledged)
            | (StoredEventState::Claimed, StoredEventState::Rejected)
            | (StoredEventState::Claimed, StoredEventState::DeadLetter)
            | (StoredEventState::Rejected, StoredEventState::Discarded)
            | (StoredEventState::DeadLetter, StoredEventState::Discarded)
            | (StoredEventState::DeadLetter, StoredEventState::Pending)
    )
}

/// Get all valid target states from a given state.
#[must_use]
pub fn valid_targets(from: StoredEventState) -> &'static [StoredEventState] {
    match from {
        StoredEventState::Pending => &[
            StoredEventState::Claimed,
            StoredEventState::DeadLetter,
            StoredEventState::Discarded,
        ],
        StoredEventState::Claimed => &[
            StoredEventState::Pending,
            StoredEventState::Acknowledged,
            StoredEventState::Rejected,
            StoredEventState::DeadLetter,
        ],
        StoredEventState::Acknowledged => &[],
        StoredEventState::Rejected => &[StoredEventState::Discarded],
        StoredEventState::DeadLetter => &[
            StoredEventState::Discarded,
            StoredEventState::Pending,
        ],
        StoredEventState::Discarded => &[],
    }
}

/// Check if a state can receive new persistence commands.
#[must_use]
pub fn accepts_new_events(state: StoredEventState) -> bool {
    matches!(state, StoredEventState::Pending)
}

/// Check if a state is eligible for claiming.
#[must_use]
pub fn is_claimable(state: StoredEventState) -> bool {
    matches!(state, StoredEventState::Pending)
}

/// Check if a state is eligible for retention or deletion.
///
/// Terminal states whose events are no longer in flight are eligible
/// for garbage collection by the retention sweeper.
#[must_use]
pub fn is_retention_eligible(state: StoredEventState) -> bool {
    matches!(
        state,
        StoredEventState::Discarded | StoredEventState::DeadLetter
    )
}

/// Audit metadata required for dead-letter recovery transitions.
///
/// When an operator recovers an event from the dead-letter state back to
/// `Pending`, this struct must accompany the transition to provide
/// a full audit trail.
pub struct TransitionAudit {
    /// The state the event is transitioning from (should be `DeadLetter`).
    pub from: StoredEventState,
    /// The state the event is transitioning to (should be `Pending`).
    pub to: StoredEventState,
    /// Human-readable explanation for why recovery is being performed.
    pub reason: String,
    /// Unix epoch timestamp in milliseconds when recovery was initiated.
    pub timestamp_ms: u64,
    /// Identifier of the operator or service performing the recovery.
    pub operator: String,
}

/// Validates a recovery transition from `DeadLetter` back to `Pending`.
///
/// For a `DeadLetter → Pending` transition, valid audit metadata with a
/// non-empty `reason` is required. All other transitions are validated
/// using the standard transition matrix.
///
/// # Errors
///
/// Returns `Err(StorageError::InvalidTransition)` if the transition is
/// not permitted by the state machine, or if a dead-letter recovery is
/// attempted without a valid `TransitionAudit`.
pub fn validate_recovery_transition(
    from: StoredEventState,
    to: StoredEventState,
    audit: Option<&TransitionAudit>,
) -> Result<(), StorageError> {
    if !is_valid_transition(from, to) {
        return Err(StorageError::invalid_transition(format!(
            "{from:?} -> {to:?}"
        )));
    }

    if from == StoredEventState::DeadLetter && to == StoredEventState::Pending {
        match audit {
            Some(audit) if !audit.reason.is_empty() => Ok(()),
            _ => Err(StorageError::invalid_transition(format!(
                "{from:?} -> {to:?}"
            ))),
        }
    } else {
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    // ── helpers ──────────────────────────────────────────────────────────

    fn all_states() -> [StoredEventState; 6] {
        [
            StoredEventState::Pending,
            StoredEventState::Claimed,
            StoredEventState::Acknowledged,
            StoredEventState::Rejected,
            StoredEventState::DeadLetter,
            StoredEventState::Discarded,
        ]
    }

    fn audit() -> TransitionAudit {
        TransitionAudit {
            from: StoredEventState::DeadLetter,
            to: StoredEventState::Pending,
            reason: "transient upstream outage resolved".into(),
            timestamp_ms: 1_700_000_000_000,
            operator: "admin@example.com".into(),
        }
    }

    // ── valid transitions ────────────────────────────────────────────────

    #[test]
    fn pending_to_claimed_succeeds() {
        assert!(is_valid_transition(StoredEventState::Pending, StoredEventState::Claimed));
    }

    #[test]
    fn pending_to_dead_letter_succeeds() {
        assert!(is_valid_transition(
            StoredEventState::Pending,
            StoredEventState::DeadLetter
        ));
    }

    #[test]
    fn pending_to_discarded_succeeds() {
        assert!(is_valid_transition(
            StoredEventState::Pending,
            StoredEventState::Discarded
        ));
    }

    #[test]
    fn claimed_to_pending_succeeds() {
        assert!(is_valid_transition(
            StoredEventState::Claimed,
            StoredEventState::Pending
        ));
    }

    #[test]
    fn claimed_to_acknowledged_succeeds() {
        assert!(is_valid_transition(
            StoredEventState::Claimed,
            StoredEventState::Acknowledged
        ));
    }

    #[test]
    fn claimed_to_rejected_succeeds() {
        assert!(is_valid_transition(
            StoredEventState::Claimed,
            StoredEventState::Rejected
        ));
    }

    #[test]
    fn claimed_to_dead_letter_succeeds() {
        assert!(is_valid_transition(
            StoredEventState::Claimed,
            StoredEventState::DeadLetter
        ));
    }

    #[test]
    fn rejected_to_discarded_succeeds() {
        assert!(is_valid_transition(
            StoredEventState::Rejected,
            StoredEventState::Discarded
        ));
    }

    #[test]
    fn dead_letter_to_discarded_succeeds() {
        assert!(is_valid_transition(
            StoredEventState::DeadLetter,
            StoredEventState::Discarded
        ));
    }

    #[test]
    fn dead_letter_to_pending_succeeds() {
        assert!(is_valid_transition(
            StoredEventState::DeadLetter,
            StoredEventState::Pending
        ));
    }

    #[test]
    fn validate_transition_ok_for_every_valid_pair() {
        let valid = [
            (
                StoredEventState::Pending,
                StoredEventState::Claimed,
            ),
            (
                StoredEventState::Pending,
                StoredEventState::DeadLetter,
            ),
            (
                StoredEventState::Pending,
                StoredEventState::Discarded,
            ),
            (
                StoredEventState::Claimed,
                StoredEventState::Pending,
            ),
            (
                StoredEventState::Claimed,
                StoredEventState::Acknowledged,
            ),
            (
                StoredEventState::Claimed,
                StoredEventState::Rejected,
            ),
            (
                StoredEventState::Claimed,
                StoredEventState::DeadLetter,
            ),
            (
                StoredEventState::Rejected,
                StoredEventState::Discarded,
            ),
            (
                StoredEventState::DeadLetter,
                StoredEventState::Discarded,
            ),
            (
                StoredEventState::DeadLetter,
                StoredEventState::Pending,
            ),
        ];

        for (from, to) in valid {
            assert!(
                validate_transition(from, to).is_ok(),
                "expected Ok for {from:?} → {to:?}"
            );
        }
    }

    // ── invalid transitions ──────────────────────────────────────────────

    #[test]
    fn every_invalid_transition_fails() {
        let valid = [
            (
                StoredEventState::Pending,
                StoredEventState::Claimed,
            ),
            (
                StoredEventState::Pending,
                StoredEventState::DeadLetter,
            ),
            (
                StoredEventState::Pending,
                StoredEventState::Discarded,
            ),
            (
                StoredEventState::Claimed,
                StoredEventState::Pending,
            ),
            (
                StoredEventState::Claimed,
                StoredEventState::Acknowledged,
            ),
            (
                StoredEventState::Claimed,
                StoredEventState::Rejected,
            ),
            (
                StoredEventState::Claimed,
                StoredEventState::DeadLetter,
            ),
            (
                StoredEventState::Rejected,
                StoredEventState::Discarded,
            ),
            (
                StoredEventState::DeadLetter,
                StoredEventState::Discarded,
            ),
            (
                StoredEventState::DeadLetter,
                StoredEventState::Pending,
            ),
        ];

        for from in all_states() {
            for to in all_states() {
                let should_be_valid = valid.contains(&(from, to));
                let result = validate_transition(from, to);
                assert_eq!(
                    result.is_ok(),
                    should_be_valid,
                    "{from:?} → {to:?}: expected {}, got {result:?}",
                    if should_be_valid {
                        "Ok"
                    } else {
                        "Err"
                    }
                );
            }
        }
    }

    #[test]
    fn acknowledged_is_terminal() {
        for to in all_states() {
            assert!(
                !is_valid_transition(StoredEventState::Acknowledged, to),
                "Acknowledged → {to:?} should be invalid"
            );
        }
    }

    #[test]
    fn discarded_is_terminal() {
        for to in all_states() {
            assert!(
                !is_valid_transition(StoredEventState::Discarded, to),
                "Discarded → {to:?} should be invalid"
            );
        }
    }

    #[test]
    fn pending_to_self_is_invalid() {
        assert!(!is_valid_transition(
            StoredEventState::Pending,
            StoredEventState::Pending
        ));
    }

    #[test]
    fn claimed_to_discarded_is_invalid() {
        assert!(!is_valid_transition(
            StoredEventState::Claimed,
            StoredEventState::Discarded
        ));
    }

    #[test]
    fn rejected_to_pending_is_invalid() {
        assert!(!is_valid_transition(
            StoredEventState::Rejected,
            StoredEventState::Pending
        ));
    }

    #[test]
    fn dead_letter_to_claimed_is_invalid() {
        assert!(!is_valid_transition(
            StoredEventState::DeadLetter,
            StoredEventState::Claimed
        ));
    }

    // ── dead-letter recovery ─────────────────────────────────────────────

    #[test]
    fn dead_letter_recovery_with_audit_succeeds() {
        let a = audit();
        assert!(validate_recovery_transition(
            StoredEventState::DeadLetter,
            StoredEventState::Pending,
            Some(&a)
        )
        .is_ok());
    }

    #[test]
    fn dead_letter_recovery_without_audit_fails() {
        assert!(validate_recovery_transition(
            StoredEventState::DeadLetter,
            StoredEventState::Pending,
            None
        )
        .is_err());
    }

    #[test]
    fn dead_letter_recovery_with_empty_reason_fails() {
        let a = TransitionAudit {
            from: StoredEventState::DeadLetter,
            to: StoredEventState::Pending,
            reason: String::new(),
            timestamp_ms: 0,
            operator: "admin".into(),
        };
        assert!(validate_recovery_transition(
            StoredEventState::DeadLetter,
            StoredEventState::Pending,
            Some(&a)
        )
        .is_err());
    }

    #[test]
    fn recovery_non_recovery_transition_validates_normally() {
        let a = audit();
        assert!(validate_recovery_transition(
            StoredEventState::Pending,
            StoredEventState::Claimed,
            Some(&a)
        )
        .is_ok());
    }

    #[test]
    fn recovery_invalid_transition_fails_even_with_audit() {
        let a = audit();
        assert!(validate_recovery_transition(
            StoredEventState::Pending,
            StoredEventState::Acknowledged,
            Some(&a)
        )
        .is_err());
    }

    // ── valid_targets ────────────────────────────────────────────────────

    #[test]
    fn valid_targets_pending() {
        assert_eq!(
            valid_targets(StoredEventState::Pending),
            &[
                StoredEventState::Claimed,
                StoredEventState::DeadLetter,
                StoredEventState::Discarded,
            ]
        );
    }

    #[test]
    fn valid_targets_claimed() {
        assert_eq!(
            valid_targets(StoredEventState::Claimed),
            &[
                StoredEventState::Pending,
                StoredEventState::Acknowledged,
                StoredEventState::Rejected,
                StoredEventState::DeadLetter,
            ]
        );
    }

    #[test]
    fn valid_targets_acknowledged_is_empty() {
        assert!(valid_targets(StoredEventState::Acknowledged).is_empty());
    }

    #[test]
    fn valid_targets_rejected() {
        assert_eq!(
            valid_targets(StoredEventState::Rejected),
            &[StoredEventState::Discarded]
        );
    }

    #[test]
    fn valid_targets_dead_letter() {
        assert_eq!(
            valid_targets(StoredEventState::DeadLetter),
            &[
                StoredEventState::Discarded,
                StoredEventState::Pending,
            ]
        );
    }

    #[test]
    fn valid_targets_discarded_is_empty() {
        assert!(valid_targets(StoredEventState::Discarded).is_empty());
    }

    #[test]
    fn valid_targets_consistent_with_is_valid_transition() {
        for from in all_states() {
            let targets = valid_targets(from);
            for to in all_states() {
                assert_eq!(
                    targets.contains(&to),
                    is_valid_transition(from, to),
                    "consistency check failed for {from:?} → {to:?}"
                );
            }
        }
    }

    // ── accepts_new_events ───────────────────────────────────────────────

    #[test]
    fn accepts_new_events_only_pending() {
        for state in all_states() {
            assert_eq!(
                accepts_new_events(state),
                state == StoredEventState::Pending,
                "accepts_new_events({state:?}) returned unexpected value"
            );
        }
    }

    // ── is_claimable ─────────────────────────────────────────────────────

    #[test]
    fn is_claimable_only_pending() {
        for state in all_states() {
            assert_eq!(
                is_claimable(state),
                state == StoredEventState::Pending,
                "is_claimable({state:?}) returned unexpected value"
            );
        }
    }

    // ── is_retention_eligible ────────────────────────────────────────────

    #[test]
    fn is_retention_eligible_for_discarded_and_dead_letter() {
        for state in all_states() {
            let expected =
                state == StoredEventState::Discarded || state == StoredEventState::DeadLetter;
            assert_eq!(
                is_retention_eligible(state),
                expected,
                "is_retention_eligible({state:?}) returned unexpected value"
            );
        }
    }
}
