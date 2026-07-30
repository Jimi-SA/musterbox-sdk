use serde::{Deserialize, Serialize};
use std::fmt;

// ── Storage Event ID ──────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StorageEventId(pub u64);

impl fmt::Display for StorageEventId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

// ── Lease Owner ID ────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LeaseOwnerId(pub String);

impl fmt::Display for LeaseOwnerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

// ── Stored Event State ────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredEventState {
    Pending,
    Claimed,
    Acknowledged,
    Rejected,
    DeadLetter,
    Discarded,
}

impl StoredEventState {
    pub const ALL: &'static [StoredEventState] = &[
        Self::Pending,
        Self::Claimed,
        Self::Acknowledged,
        Self::Rejected,
        Self::DeadLetter,
        Self::Discarded,
    ];

    /// Returns `true` for terminal states that will never transition further.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Acknowledged | Self::Rejected | Self::DeadLetter | Self::Discarded
        )
    }

    /// Returns `true` for states that represent in-flight processing.
    #[must_use]
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Pending | Self::Claimed)
    }

    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Claimed => "claimed",
            Self::Acknowledged => "acknowledged",
            Self::Rejected => "rejected",
            Self::DeadLetter => "dead_letter",
            Self::Discarded => "discarded",
        }
    }
}

impl fmt::Display for StoredEventState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

// ── Stored Event ──────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct StoredEvent {
    pub storage_id: StorageEventId,
    pub message_id: String,
    pub content_fingerprint: String,
    pub envelope_fingerprint: String,
    pub session_id: Option<String>,
    pub game_id: Option<String>,
    pub sequence_number: Option<u64>,
    pub sequence_scope: Option<String>,
    pub state: StoredEventState,
    pub attempt_count: u32,
    pub created_at: u64,
    pub persisted_at: u64,
    pub last_attempt_at: Option<u64>,
    pub acknowledged_at: Option<u64>,
    pub rejected_at: Option<u64>,
    pub dead_lettered_at: Option<u64>,
    pub discarded_at: Option<u64>,
    pub next_attempt_at: Option<u64>,
    pub lease_owner: Option<String>,
    pub lease_expires_at: Option<u64>,
    pub last_error_code: Option<String>,
    pub last_error_message: Option<String>,
    pub canonical_envelope: Vec<u8>,
}

// ── Storage Configuration ─────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageBackendKind {
    Memory,
    Sqlite,
}

#[derive(Clone)]
pub struct StorageConfig {
    pub backend: StorageBackendKind,
    pub database_path: Option<String>,
    pub max_database_bytes: Option<u64>,
    pub max_pending_events: Option<u64>,
    pub max_claimed_events: Option<u64>,
    pub max_event_bytes: Option<u64>,
    pub max_batch_bytes: Option<u64>,
    pub max_error_detail_bytes: Option<u64>,
    pub max_acknowledged_retained: Option<u64>,
    pub max_rejected_retained: Option<u64>,
    pub max_dead_letter_retained: Option<u64>,
    pub max_discarded_retained: Option<u64>,
    pub acknowledged_retention_days: Option<u32>,
    pub rejected_retention_days: Option<u32>,
    pub dead_letter_retention_days: Option<u32>,
    pub default_lease_duration_secs: Option<u64>,
    pub max_attempts_before_dead_letter: Option<u32>,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            backend: StorageBackendKind::Memory,
            database_path: None,
            max_database_bytes: None,
            max_pending_events: Some(100_000),
            max_claimed_events: Some(1_000),
            max_event_bytes: Some(1024 * 1024),
            max_batch_bytes: Some(4 * 1024 * 1024),
            max_error_detail_bytes: Some(4096),
            max_acknowledged_retained: Some(10_000),
            max_rejected_retained: Some(10_000),
            max_dead_letter_retained: Some(100_000),
            max_discarded_retained: Some(10_000),
            acknowledged_retention_days: Some(30),
            rejected_retention_days: Some(7),
            dead_letter_retention_days: Some(90),
            default_lease_duration_secs: Some(300),
            max_attempts_before_dead_letter: Some(5),
        }
    }
}

// ── Claim Request / Response ──────────────────────────────────────

pub struct ClaimRequest {
    pub owner: LeaseOwnerId,
    pub maximum_events: usize,
    pub maximum_bytes: usize,
    pub lease_duration_secs: u64,
    pub now_ms: u64,
}

pub struct ClaimedBatch {
    pub events: Vec<StoredEvent>,
    pub total_bytes: usize,
    pub events_claimed: usize,
}

// ── Acknowledge / Reject / Release Requests ──────────────────────

pub struct AcknowledgeRequest {
    pub storage_id: StorageEventId,
    pub owner: LeaseOwnerId,
    pub now_ms: u64,
}

pub struct RejectRequest {
    pub storage_id: StorageEventId,
    pub owner: Option<LeaseOwnerId>,
    pub error_code: String,
    pub error_message: String,
    pub now_ms: u64,
}

pub struct ReleaseClaimRequest {
    pub storage_id: StorageEventId,
    pub owner: LeaseOwnerId,
    pub reschedule: bool,
    pub now_ms: u64,
}

pub struct RecoveryReport {
    pub claims_inspected: u64,
    pub claims_recovered: u64,
    pub claims_unchanged: u64,
    pub failures: u64,
}

pub struct RetentionReport {
    pub acknowledged_removed: u64,
    pub rejected_removed: u64,
    pub dead_letter_removed: u64,
    pub discarded_removed: u64,
    pub total_removed: u64,
}

pub struct CompactionReport {
    pub retention: RetentionReport,
    pub database_bytes_before: Option<u64>,
    pub database_bytes_after: Option<u64>,
}

pub struct QuotaStatus {
    pub pending_events: u64,
    pub claimed_events: u64,
    pub acknowledged_events: u64,
    pub rejected_events: u64,
    pub dead_letter_events: u64,
    pub discarded_events: u64,
    pub total_bytes: Option<u64>,
    pub quota_bytes: Option<u64>,
    pub quota_pressure: bool,
}

// ── Storage Health ────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageHealthStatus {
    Healthy,
    Degraded,
    ReadOnly,
    QuotaPressure,
    Corrupted,
    Unavailable,
}

pub struct StorageHealth {
    pub status: StorageHealthStatus,
    pub backend: StorageBackendKind,
    pub schema_version: u32,
    pub writable: bool,
    pub pending_events: u64,
    pub claimed_events: u64,
    pub acknowledged_events: u64,
    pub rejected_events: u64,
    pub dead_letter_events: u64,
    pub discarded_events: u64,
    pub database_bytes: Option<u64>,
    pub quota_bytes: Option<u64>,
    pub oldest_pending_age_ms: Option<u64>,
    pub expired_claims: u64,
    pub corruption_count: u64,
}

// ── Storage Diagnostics ───────────────────────────────────────────

pub struct EventStateCounts {
    pub pending: u64,
    pub claimed: u64,
    pub acknowledged: u64,
    pub rejected: u64,
    pub dead_letter: u64,
    pub discarded: u64,
}

pub struct StorageDiagnostics {
    pub backend: StorageBackendKind,
    pub schema_version: u32,
    pub migration_status: String,
    pub event_state_counts: EventStateCounts,
    pub quota: QuotaStatus,
    pub oldest_pending_age_ms: Option<u64>,
    pub expired_claims: u64,
    pub corruption_count: u64,
    pub database_bytes: Option<u64>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    // ── StoredEventState ──────────────────────────────────────────

    #[test]
    fn all_states_count() {
        assert_eq!(StoredEventState::ALL.len(), 6);
    }

    #[test]
    fn pending_is_active_not_terminal() {
        let s = StoredEventState::Pending;
        assert!(s.is_active());
        assert!(!s.is_terminal());
    }

    #[test]
    fn claimed_is_active_not_terminal() {
        let s = StoredEventState::Claimed;
        assert!(s.is_active());
        assert!(!s.is_terminal());
    }

    #[test]
    fn acknowledged_is_terminal_not_active() {
        let s = StoredEventState::Acknowledged;
        assert!(s.is_terminal());
        assert!(!s.is_active());
    }

    #[test]
    fn rejected_is_terminal_not_active() {
        let s = StoredEventState::Rejected;
        assert!(s.is_terminal());
        assert!(!s.is_active());
    }

    #[test]
    fn dead_letter_is_terminal_not_active() {
        let s = StoredEventState::DeadLetter;
        assert!(s.is_terminal());
        assert!(!s.is_active());
    }

    #[test]
    fn discarded_is_terminal_not_active() {
        let s = StoredEventState::Discarded;
        assert!(s.is_terminal());
        assert!(!s.is_active());
    }

    #[test]
    fn as_str_roundtrip() {
        for &state in StoredEventState::ALL {
            let s = state.as_str();
            match state {
                StoredEventState::Pending => assert_eq!(s, "pending"),
                StoredEventState::Claimed => assert_eq!(s, "claimed"),
                StoredEventState::Acknowledged => assert_eq!(s, "acknowledged"),
                StoredEventState::Rejected => assert_eq!(s, "rejected"),
                StoredEventState::DeadLetter => assert_eq!(s, "dead_letter"),
                StoredEventState::Discarded => assert_eq!(s, "discarded"),
            }
        }
    }

    #[test]
    fn display_matches_as_str() {
        for &state in StoredEventState::ALL {
            assert_eq!(format!("{state}"), state.as_str());
        }
    }

    #[test]
    fn serde_roundtrip() {
        for &state in StoredEventState::ALL {
            let json = serde_json::to_string(&state).unwrap();
            let back: StoredEventState = serde_json::from_str(&json).unwrap();
            assert_eq!(state, back);
        }
    }

    #[test]
    fn serde_rename_snake_case() {
        let json = serde_json::to_string(&StoredEventState::DeadLetter).unwrap();
        assert_eq!(json, "\"dead_letter\"");
    }

    #[test]
    fn partial_ord_ordering() {
        assert!(StoredEventState::Pending < StoredEventState::Claimed);
        assert!(StoredEventState::Claimed < StoredEventState::Acknowledged);
        assert!(StoredEventState::Acknowledged < StoredEventState::Rejected);
        assert!(StoredEventState::Rejected < StoredEventState::DeadLetter);
        assert!(StoredEventState::DeadLetter < StoredEventState::Discarded);
    }

    // ── StorageEventId ────────────────────────────────────────────

    #[test]
    fn storage_event_id_display() {
        assert_eq!(format!("{}", StorageEventId(42)), "42");
        assert_eq!(format!("{}", StorageEventId(0)), "0");
    }

    #[test]
    fn storage_event_id_ordering() {
        assert!(StorageEventId(1) < StorageEventId(2));
        assert!(StorageEventId(100) > StorageEventId(99));
    }

    // ── LeaseOwnerId ──────────────────────────────────────────────

    #[test]
    fn lease_owner_id_display() {
        let id = LeaseOwnerId("worker-7".into());
        assert_eq!(format!("{id}"), "worker-7");
    }

    #[test]
    fn lease_owner_id_equality() {
        let a = LeaseOwnerId("a".into());
        let b = LeaseOwnerId("a".into());
        let c = LeaseOwnerId("b".into());
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    // ── StorageConfig defaults ────────────────────────────────────

    #[test]
    fn default_config_is_memory_backend() {
        let cfg = StorageConfig::default();
        assert_eq!(cfg.backend, StorageBackendKind::Memory);
    }

    #[test]
    fn default_config_has_sensible_limits() {
        let cfg = StorageConfig::default();
        assert_eq!(cfg.max_pending_events, Some(100_000));
        assert_eq!(cfg.max_claimed_events, Some(1_000));
        assert_eq!(cfg.max_event_bytes, Some(1024 * 1024));
        assert_eq!(cfg.max_batch_bytes, Some(4 * 1024 * 1024));
        assert_eq!(cfg.default_lease_duration_secs, Some(300));
        assert_eq!(cfg.max_attempts_before_dead_letter, Some(5));
        assert_eq!(cfg.acknowledged_retention_days, Some(30));
        assert_eq!(cfg.rejected_retention_days, Some(7));
        assert_eq!(cfg.dead_letter_retention_days, Some(90));
    }

    #[test]
    fn default_config_database_path_is_none() {
        let cfg = StorageConfig::default();
        assert!(cfg.database_path.is_none());
        assert!(cfg.max_database_bytes.is_none());
    }

    // ── StorageBackendKind serde ───────────────────────────────────

    #[test]
    fn backend_kind_serde_roundtrip() {
        let variants = [StorageBackendKind::Memory, StorageBackendKind::Sqlite];
        for v in variants {
            let json = serde_json::to_string(&v).unwrap();
            let back: StorageBackendKind = serde_json::from_str(&json).unwrap();
            assert_eq!(v, back);
        }
    }

    // ── StorageHealthStatus serde ──────────────────────────────────

    #[test]
    fn health_status_serde_roundtrip() {
        let variants = [
            StorageHealthStatus::Healthy,
            StorageHealthStatus::Degraded,
            StorageHealthStatus::ReadOnly,
            StorageHealthStatus::QuotaPressure,
            StorageHealthStatus::Corrupted,
            StorageHealthStatus::Unavailable,
        ];
        for v in variants {
            let json = serde_json::to_string(&v).unwrap();
            let back: StorageHealthStatus = serde_json::from_str(&json).unwrap();
            assert_eq!(v, back);
        }
    }
}
