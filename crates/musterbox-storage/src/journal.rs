use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::StorageError;
use crate::model::{
    AcknowledgeRequest, ClaimRequest, ClaimedBatch, CompactionReport, QuotaStatus,
    RejectRequest, ReleaseClaimRequest, RecoveryReport, RetentionReport, StorageConfig,
    StorageDiagnostics, StorageEventId, StorageHealth, StoredEvent,
};

/// Core event journal trait. Both in-memory and SQLite backends implement this.
pub trait EventJournal: Send + Sync {
    /// Append a single validated event (canonical JSON bytes + metadata).
    /// The caller must provide pre-serialized canonical envelope bytes.
    fn append(
        &self,
        message_id: &str,
        canonical_envelope: &[u8],
        content_fingerprint: &str,
        envelope_fingerprint: &str,
        session_id: Option<&str>,
        game_id: Option<&str>,
        sequence_number: Option<u64>,
        sequence_scope: Option<&str>,
        now_ms: u64,
    ) -> Result<StoredEvent, StorageError>;

    /// Append a batch of events atomically.
    fn append_batch(
        &self,
        batch: Vec<AppendRequest>,
        now_ms: u64,
    ) -> Result<Vec<StoredEvent>, StorageError>;

    /// Claim pending events for delivery.
    fn claim_pending(
        &self,
        request: ClaimRequest,
    ) -> Result<ClaimedBatch, StorageError>;

    /// Acknowledge a claimed event.
    fn acknowledge(
        &self,
        request: AcknowledgeRequest,
    ) -> Result<(), StorageError>;

    /// Permanently reject a claimed event.
    fn reject(
        &self,
        request: RejectRequest,
    ) -> Result<(), StorageError>;

    /// Release a claim (back to pending or dead-letter).
    fn release_claim(
        &self,
        request: ReleaseClaimRequest,
    ) -> Result<(), StorageError>;

    /// Recover expired claims back to pending.
    fn recover_expired_claims(
        &self,
        now_ms: u64,
    ) -> Result<RecoveryReport, StorageError>;

    /// Explicitly dead-letter an event.
    fn dead_letter(
        &self,
        storage_id: StorageEventId,
        error_code: &str,
        error_message: &str,
        now_ms: u64,
    ) -> Result<(), StorageError>;

    /// Explicitly discard an event (pending or terminal).
    fn discard(
        &self,
        storage_id: StorageEventId,
        now_ms: u64,
    ) -> Result<(), StorageError>;

    /// Requeue a dead-lettered event back to pending (requires audit).
    fn requeue_dead_letter(
        &self,
        storage_id: StorageEventId,
        reason: &str,
        operator: &str,
        now_ms: u64,
    ) -> Result<(), StorageError>;

    /// Get a specific event by storage ID.
    fn get_event(
        &self,
        storage_id: StorageEventId,
    ) -> Result<Option<StoredEvent>, StorageError>;

    /// Get a specific event by message ID.
    fn get_event_by_message_id(
        &self,
        message_id: &str,
    ) -> Result<Option<StoredEvent>, StorageError>;

    /// Run retention on terminal states.
    fn run_retention(
        &self,
        now_ms: u64,
        max_age_ms: Option<u64>,
        max_count: Option<u64>,
    ) -> Result<RetentionReport, StorageError>;

    /// Run compaction (retention + potential VACUUM for SQLite).
    fn compact(
        &self,
        now_ms: u64,
        dry_run: bool,
    ) -> Result<CompactionReport, StorageError>;

    /// Get storage health.
    fn health(&self) -> Result<StorageHealth, StorageError>;

    /// Get detailed diagnostics.
    fn diagnostics(&self) -> Result<StorageDiagnostics, StorageError>;

    /// Check quota status.
    fn quota_status(&self) -> Result<QuotaStatus, StorageError>;

    /// Close the storage (flush, release resources).
    fn close(&self) -> Result<(), StorageError>;
}

/// Request type for batch append.
pub struct AppendRequest {
    pub message_id: String,
    pub canonical_envelope: Vec<u8>,
    pub content_fingerprint: String,
    pub envelope_fingerprint: String,
    pub session_id: Option<String>,
    pub game_id: Option<String>,
    pub sequence_number: Option<u64>,
    pub sequence_scope: Option<String>,
}

/// Higher-level storage abstraction wrapping an [`EventJournal`] with lifecycle management.
pub trait StorageBackend: Send + Sync {
    /// Returns a reference to the underlying journal.
    fn journal(&self) -> &dyn EventJournal;

    /// Returns the storage configuration.
    fn config(&self) -> &StorageConfig;

    /// Initialize or migrate the storage schema.
    fn initialize(&self) -> Result<(), StorageError>;

    /// Gracefully shut down, flushing all pending writes.
    fn shutdown(&self) -> Result<(), StorageError>;
}

/// Abstraction over time source for deterministic testing.
pub trait StorageClock: Send + Sync {
    /// Returns the current time in milliseconds since the Unix epoch.
    fn now_ms(&self) -> u64;
}

/// Wall-clock time source using the system clock.
pub struct SystemClock;

impl StorageClock for SystemClock {
    fn now_ms(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_else(|_| std::time::Duration::from_secs(0))
            .as_millis()
            .try_into()
            .unwrap_or(u64::MAX)
    }
}

/// Deterministic clock for tests and replays.
pub struct ManualStorageClock {
    pub now_ms: AtomicU64,
}

impl ManualStorageClock {
    /// Create a new manual clock starting at the given millisecond.
    pub fn new(initial_ms: u64) -> Self {
        Self {
            now_ms: AtomicU64::new(initial_ms),
        }
    }

    /// Advance the clock by the given number of milliseconds.
    pub fn advance(&self, ms: u64) {
        self.now_ms.fetch_add(ms, Ordering::SeqCst);
    }

    /// Set the clock to an absolute value.
    pub fn set(&self, ms: u64) {
        self.now_ms.store(ms, Ordering::SeqCst);
    }
}

impl StorageClock for ManualStorageClock {
    fn now_ms(&self) -> u64 {
        self.now_ms.load(Ordering::SeqCst)
    }
}

/// Provides filesystem paths for storage databases.
pub trait StoragePathProvider: Send + Sync {
    /// Resolve a database name to a concrete filesystem path.
    fn database_path(&self, name: &str) -> Result<PathBuf, StorageError>;
}

/// Returns paths rooted at a caller-supplied directory.
pub struct ExplicitPathProvider {
    path: PathBuf,
}

impl ExplicitPathProvider {
    /// Create a provider rooted at the given directory.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

impl StoragePathProvider for ExplicitPathProvider {
    fn database_path(&self, name: &str) -> Result<PathBuf, StorageError> {
        Ok(self.path.join(name))
    }
}

/// Returns paths in the OS temporary directory.
pub struct TempPathProvider;

impl StoragePathProvider for TempPathProvider {
    fn database_path(&self, name: &str) -> Result<PathBuf, StorageError> {
        Ok(std::env::temp_dir().join(name))
    }
}

/// Returns `:memory:` for in-memory SQLite databases.
pub struct InMemoryPathProvider;

impl StoragePathProvider for InMemoryPathProvider {
    fn database_path(&self, _name: &str) -> Result<PathBuf, StorageError> {
        Ok(PathBuf::from(":memory:"))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn manual_clock_starts_at_initial_value() {
        let clock = ManualStorageClock::new(1_000);
        assert_eq!(clock.now_ms(), 1_000);
    }

    #[test]
    fn manual_clock_advance() {
        let clock = ManualStorageClock::new(100);
        clock.advance(250);
        assert_eq!(clock.now_ms(), 350);
    }

    #[test]
    fn manual_clock_set() {
        let clock = ManualStorageClock::new(100);
        clock.set(999);
        assert_eq!(clock.now_ms(), 999);
    }

    #[test]
    fn explicit_path_provider_joins_correctly() {
        let provider = ExplicitPathProvider::new("/data/store");
        let path = provider.database_path("journal.db").unwrap();
        assert_eq!(path, PathBuf::from("/data/store/journal.db"));
    }

    #[test]
    fn temp_path_provider_uses_system_temp_dir() {
        let provider = TempPathProvider;
        let path = provider.database_path("test.db").unwrap();
        assert_eq!(path.parent(), Some(std::env::temp_dir().as_path()));
        assert_eq!(path.file_name().unwrap(), "test.db");
    }

    #[test]
    fn in_memory_path_provider_returns_memory_marker() {
        let provider = InMemoryPathProvider;
        let path = provider.database_path("anything.db").unwrap();
        assert_eq!(path, PathBuf::from(":memory:"));
    }
}
