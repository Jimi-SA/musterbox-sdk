//! # musterbox-storage
//!
//! Durable local event journal for the MusterBox SDK.
//!
//! Provides bounded, crash-safe local persistence for validated outbound events
//! without depending on the MusterBox backend. Supports in-memory (testing) and
//! SQLite (durable) backends through a shared `EventJournal` trait.
//!
//! ## Architecture
//!
//! ```text
//! Game Engine → Runtime Command Queue → Runtime Storage Worker → EventJournal
//!                                                                         ├── In-Memory
//!                                                                         └── SQLite
//! ```

#![allow(
    clippy::module_name_repetitions,
    clippy::must_use_candidate,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::doc_markdown,
    clippy::option_if_let_else,
    clippy::unused_self,
    clippy::similar_names,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::redundant_closure_for_method_calls,
    clippy::items_after_statements,
    clippy::manual_string_new,
    clippy::unreadable_literal,
    clippy::empty_line_after_doc_comments,
    clippy::format_push_string,
    clippy::single_match_else,
    clippy::match_same_arms,
    clippy::if_not_else,
    clippy::too_many_lines,
    clippy::wildcard_imports,
    clippy::struct_field_names,
    clippy::significant_drop_tightening,
    clippy::too_many_arguments,
    clippy::missing_const_for_fn,
    clippy::use_self,
    clippy::unnecessary_wraps,
    clippy::needless_pass_by_value,
    clippy::needless_type_cast,
    clippy::unnested_or_patterns,
    clippy::branches_sharing_code,
    clippy::redundant_clone,
    clippy::cast_lossless,
    clippy::needless_raw_string_hashes,
    clippy::map_clone,
    clippy::unwrap_used,
    clippy::expect_used
)]

pub mod error;
pub mod journal;
pub mod memory;
pub mod model;
pub mod retry;
pub mod transition;

#[cfg(feature = "sqlite")]
pub mod sqlite;

// Re-exports
pub use error::StorageError;
pub use journal::{
    AppendRequest, EventJournal, ExplicitPathProvider, InMemoryPathProvider, ManualStorageClock,
    StorageClock, StoragePathProvider, SystemClock, TempPathProvider,
};
pub use memory::MemoryEventJournal;
pub use model::*;
pub use retry::{ExponentialBackoff, FixedInterval, LinearBackoff, NoRetry, RetrySchedule};
pub use transition::{is_valid_transition, validate_transition};

#[cfg(feature = "sqlite")]
pub use sqlite::SqliteEventJournal;

/// Current storage schema version.
pub const STORAGE_SCHEMA_VERSION: u32 = 1;

/// Storage crate version string.
pub const STORAGE_VERSION: &str = "0.1.0";

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::journal::EventJournal;

    #[test]
    fn append_and_retrieve_event() {
        let journal = MemoryEventJournal::default();
        let envelope = serde_json::json!({"x": 1, "y": 2}).to_string().into_bytes();
        let ev = journal
            .append(
                "player.move",
                &envelope,
                "cfp",
                "efp",
                None,
                None,
                None,
                None,
                1_000_000,
            )
            .unwrap();

        let retrieved = journal.get_event(ev.storage_id).unwrap();
        assert!(retrieved.is_some());
        let retrieved = retrieved.unwrap();
        assert_eq!(retrieved.message_id, "player.move");
    }

    #[test]
    fn full_lifecycle_append_claim_acknowledge() {
        let journal = MemoryEventJournal::default();

        let envelope = serde_json::json!({"name": "test"}).to_string().into_bytes();
        let ev = journal
            .append(
                "player.join",
                &envelope,
                "cfp",
                "efp",
                None,
                None,
                None,
                None,
                1_000_000,
            )
            .unwrap();

        let claimed = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("worker-1".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();
        assert_eq!(claimed.events.len(), 1);
        assert_eq!(claimed.events[0].storage_id, ev.storage_id);

        journal
            .acknowledge(AcknowledgeRequest {
                storage_id: claimed.events[0].storage_id,
                owner: LeaseOwnerId("worker-1".into()),
                now_ms: 1_000_100,
            })
            .unwrap();

        let after = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert!(after.state.is_terminal());
    }

    #[test]
    fn storage_config_default_is_memory() {
        let config = StorageConfig::default();
        assert!(matches!(config.backend, StorageBackendKind::Memory));
    }

    #[test]
    fn schema_version_is_one() {
        assert_eq!(STORAGE_SCHEMA_VERSION, 1);
    }

    #[test]
    fn exponential_backoff_default() {
        let backoff = ExponentialBackoff::default();
        assert_eq!(backoff.base_delay_ms, 500);
        assert_eq!(backoff.max_delay_ms, 30_000);
        assert_eq!(backoff.max_attempts, 10);
        assert!(backoff.jitter_fraction > 0.0);
    }
}
