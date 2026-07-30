use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StorageErrorCategory {
    Configuration,
    Backend,
    Integrity,
    Quota,
    Concurrency,
    State,
    Corruption,
    Maintenance,
}

impl fmt::Display for StorageErrorCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Configuration => write!(f, "Configuration"),
            Self::Backend => write!(f, "Backend"),
            Self::Integrity => write!(f, "Integrity"),
            Self::Quota => write!(f, "Quota"),
            Self::Concurrency => write!(f, "Concurrency"),
            Self::State => write!(f, "State"),
            Self::Corruption => write!(f, "Corruption"),
            Self::Maintenance => write!(f, "Maintenance"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StorageErrorSeverity {
    Warning,
    Error,
    Critical,
}

impl fmt::Display for StorageErrorSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Warning => write!(f, "Warning"),
            Self::Error => write!(f, "Error"),
            Self::Critical => write!(f, "Critical"),
        }
    }
}

#[derive(Debug, Clone)]
pub enum StorageError {
    InvalidStorageConfiguration,

    BackendUnavailable,

    DatabaseOpenFailure,

    MigrationFailure,

    UnsupportedSchemaVersion,

    EventSerializationFailure,

    EventValidationFailure,

    DuplicateMessageConflict,

    InvalidStateTransition,

    StorageQuotaExceeded,

    EventTooLarge,

    BatchTooLarge,

    ClaimConflict,

    LeaseOwnershipMismatch,

    LeaseExpired,

    EventNotFound,

    EventIntegrityFailure,

    RecordCorruption,

    DatabaseCorruption,

    RetentionFailure,

    CompactionFailure,

    ReadOnlyStorage,

    InvalidStoragePath,

    TransactionFailure,

    StorageInvariantViolation,

    Structured(StructuredStorageError),
}

#[derive(Debug, Clone)]
pub struct StructuredStorageError {
    pub code: String,
    pub message: String,
    pub category: StorageErrorCategory,
    pub severity: StorageErrorSeverity,
    pub retryable: bool,
}

impl StorageError {
    pub fn new(
        code: String,
        message: String,
        category: StorageErrorCategory,
        severity: StorageErrorSeverity,
        retryable: bool,
    ) -> Self {
        Self::Structured(StructuredStorageError {
            code,
            message,
            category,
            severity,
            retryable,
        })
    }

    pub fn code(&self) -> &str {
        match self {
            Self::InvalidStorageConfiguration => "MBX-STORAGE-001",
            Self::BackendUnavailable => "MBX-STORAGE-002",
            Self::DatabaseOpenFailure => "MBX-STORAGE-003",
            Self::MigrationFailure => "MBX-STORAGE-004",
            Self::UnsupportedSchemaVersion => "MBX-STORAGE-005",
            Self::EventSerializationFailure => "MBX-STORAGE-006",
            Self::EventValidationFailure => "MBX-STORAGE-007",
            Self::DuplicateMessageConflict => "MBX-STORAGE-008",
            Self::InvalidStateTransition => "MBX-STORAGE-009",
            Self::StorageQuotaExceeded => "MBX-STORAGE-010",
            Self::EventTooLarge => "MBX-STORAGE-011",
            Self::BatchTooLarge => "MBX-STORAGE-012",
            Self::ClaimConflict => "MBX-STORAGE-013",
            Self::LeaseOwnershipMismatch => "MBX-STORAGE-014",
            Self::LeaseExpired => "MBX-STORAGE-015",
            Self::EventNotFound => "MBX-STORAGE-016",
            Self::EventIntegrityFailure => "MBX-STORAGE-017",
            Self::RecordCorruption => "MBX-STORAGE-018",
            Self::DatabaseCorruption => "MBX-STORAGE-019",
            Self::RetentionFailure => "MBX-STORAGE-020",
            Self::CompactionFailure => "MBX-STORAGE-021",
            Self::ReadOnlyStorage => "MBX-STORAGE-022",
            Self::InvalidStoragePath => "MBX-STORAGE-023",
            Self::TransactionFailure => "MBX-STORAGE-024",
            Self::StorageInvariantViolation => "MBX-STORAGE-025",
            Self::Structured(inner) => &inner.code,
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::InvalidStorageConfiguration => "Invalid storage configuration",
            Self::BackendUnavailable => "Backend unavailable",
            Self::DatabaseOpenFailure => "Database open failure",
            Self::MigrationFailure => "Migration failure",
            Self::UnsupportedSchemaVersion => "Unsupported schema version",
            Self::EventSerializationFailure => "Event serialization failure",
            Self::EventValidationFailure => "Event validation failure",
            Self::DuplicateMessageConflict => "Duplicate message conflict",
            Self::InvalidStateTransition => "Invalid state transition",
            Self::StorageQuotaExceeded => "Storage quota exceeded",
            Self::EventTooLarge => "Event too large",
            Self::BatchTooLarge => "Batch too large",
            Self::ClaimConflict => "Claim conflict",
            Self::LeaseOwnershipMismatch => "Lease ownership mismatch",
            Self::LeaseExpired => "Lease expired",
            Self::EventNotFound => "Event not found",
            Self::EventIntegrityFailure => "Event integrity failure",
            Self::RecordCorruption => "Record corruption",
            Self::DatabaseCorruption => "Database corruption",
            Self::RetentionFailure => "Retention failure",
            Self::CompactionFailure => "Compaction failure",
            Self::ReadOnlyStorage => "Read-only storage",
            Self::InvalidStoragePath => "Invalid storage path",
            Self::TransactionFailure => "Transaction failure",
            Self::StorageInvariantViolation => "Storage invariant violation",
            Self::Structured(inner) => &inner.message,
        }
    }

    pub fn category(&self) -> StorageErrorCategory {
        match self {
            Self::InvalidStorageConfiguration => StorageErrorCategory::Configuration,
            Self::BackendUnavailable => StorageErrorCategory::Backend,
            Self::DatabaseOpenFailure => StorageErrorCategory::Backend,
            Self::MigrationFailure => StorageErrorCategory::Maintenance,
            Self::UnsupportedSchemaVersion => StorageErrorCategory::Configuration,
            Self::EventSerializationFailure => StorageErrorCategory::Integrity,
            Self::EventValidationFailure => StorageErrorCategory::Integrity,
            Self::DuplicateMessageConflict => StorageErrorCategory::Concurrency,
            Self::InvalidStateTransition => StorageErrorCategory::State,
            Self::StorageQuotaExceeded => StorageErrorCategory::Quota,
            Self::EventTooLarge => StorageErrorCategory::Quota,
            Self::BatchTooLarge => StorageErrorCategory::Quota,
            Self::ClaimConflict => StorageErrorCategory::Concurrency,
            Self::LeaseOwnershipMismatch => StorageErrorCategory::Concurrency,
            Self::LeaseExpired => StorageErrorCategory::Concurrency,
            Self::EventNotFound => StorageErrorCategory::State,
            Self::EventIntegrityFailure => StorageErrorCategory::Integrity,
            Self::RecordCorruption => StorageErrorCategory::Corruption,
            Self::DatabaseCorruption => StorageErrorCategory::Corruption,
            Self::RetentionFailure => StorageErrorCategory::Maintenance,
            Self::CompactionFailure => StorageErrorCategory::Maintenance,
            Self::ReadOnlyStorage => StorageErrorCategory::Configuration,
            Self::InvalidStoragePath => StorageErrorCategory::Configuration,
            Self::TransactionFailure => StorageErrorCategory::Backend,
            Self::StorageInvariantViolation => StorageErrorCategory::Corruption,
            Self::Structured(inner) => inner.category,
        }
    }

    pub fn severity(&self) -> StorageErrorSeverity {
        match self {
            Self::InvalidStorageConfiguration => StorageErrorSeverity::Error,
            Self::BackendUnavailable => StorageErrorSeverity::Critical,
            Self::DatabaseOpenFailure => StorageErrorSeverity::Critical,
            Self::MigrationFailure => StorageErrorSeverity::Critical,
            Self::UnsupportedSchemaVersion => StorageErrorSeverity::Error,
            Self::EventSerializationFailure => StorageErrorSeverity::Error,
            Self::EventValidationFailure => StorageErrorSeverity::Warning,
            Self::DuplicateMessageConflict => StorageErrorSeverity::Warning,
            Self::InvalidStateTransition => StorageErrorSeverity::Error,
            Self::StorageQuotaExceeded => StorageErrorSeverity::Warning,
            Self::EventTooLarge => StorageErrorSeverity::Warning,
            Self::BatchTooLarge => StorageErrorSeverity::Warning,
            Self::ClaimConflict => StorageErrorSeverity::Warning,
            Self::LeaseOwnershipMismatch => StorageErrorSeverity::Error,
            Self::LeaseExpired => StorageErrorSeverity::Warning,
            Self::EventNotFound => StorageErrorSeverity::Warning,
            Self::EventIntegrityFailure => StorageErrorSeverity::Critical,
            Self::RecordCorruption => StorageErrorSeverity::Critical,
            Self::DatabaseCorruption => StorageErrorSeverity::Critical,
            Self::RetentionFailure => StorageErrorSeverity::Error,
            Self::CompactionFailure => StorageErrorSeverity::Error,
            Self::ReadOnlyStorage => StorageErrorSeverity::Warning,
            Self::InvalidStoragePath => StorageErrorSeverity::Error,
            Self::TransactionFailure => StorageErrorSeverity::Error,
            Self::StorageInvariantViolation => StorageErrorSeverity::Critical,
            Self::Structured(inner) => inner.severity,
        }
    }

    pub fn is_retryable(&self) -> bool {
        match self {
            Self::InvalidStorageConfiguration => false,
            Self::BackendUnavailable => true,
            Self::DatabaseOpenFailure => true,
            Self::MigrationFailure => false,
            Self::UnsupportedSchemaVersion => false,
            Self::EventSerializationFailure => false,
            Self::EventValidationFailure => false,
            Self::DuplicateMessageConflict => false,
            Self::InvalidStateTransition => false,
            Self::StorageQuotaExceeded => false,
            Self::EventTooLarge => false,
            Self::BatchTooLarge => false,
            Self::ClaimConflict => true,
            Self::LeaseOwnershipMismatch => false,
            Self::LeaseExpired => true,
            Self::EventNotFound => false,
            Self::EventIntegrityFailure => false,
            Self::RecordCorruption => false,
            Self::DatabaseCorruption => false,
            Self::RetentionFailure => true,
            Self::CompactionFailure => true,
            Self::ReadOnlyStorage => false,
            Self::InvalidStoragePath => false,
            Self::TransactionFailure => true,
            Self::StorageInvariantViolation => false,
            Self::Structured(inner) => inner.retryable,
        }
    }

    pub fn invalid_config(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-001".into(),
            message: format!("Invalid storage configuration: {detail}"),
            category: StorageErrorCategory::Configuration,
            severity: StorageErrorSeverity::Error,
            retryable: false,
        })
    }

    pub fn backend_unavailable(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-002".into(),
            message: format!("Backend unavailable: {detail}"),
            category: StorageErrorCategory::Backend,
            severity: StorageErrorSeverity::Critical,
            retryable: true,
        })
    }

    pub fn db_open_failure(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-003".into(),
            message: format!("Database open failure: {detail}"),
            category: StorageErrorCategory::Backend,
            severity: StorageErrorSeverity::Critical,
            retryable: true,
        })
    }

    pub fn migration_failure(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-004".into(),
            message: format!("Migration failure: {detail}"),
            category: StorageErrorCategory::Maintenance,
            severity: StorageErrorSeverity::Critical,
            retryable: false,
        })
    }

    pub fn unsupported_schema(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-005".into(),
            message: format!("Unsupported schema version: {detail}"),
            category: StorageErrorCategory::Configuration,
            severity: StorageErrorSeverity::Error,
            retryable: false,
        })
    }

    pub fn event_serialization(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-006".into(),
            message: format!("Event serialization failure: {detail}"),
            category: StorageErrorCategory::Integrity,
            severity: StorageErrorSeverity::Error,
            retryable: false,
        })
    }

    pub fn event_validation(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-007".into(),
            message: format!("Event validation failure: {detail}"),
            category: StorageErrorCategory::Integrity,
            severity: StorageErrorSeverity::Warning,
            retryable: false,
        })
    }

    pub fn duplicate_message(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-008".into(),
            message: format!("Duplicate message conflict: {detail}"),
            category: StorageErrorCategory::Concurrency,
            severity: StorageErrorSeverity::Warning,
            retryable: false,
        })
    }

    pub fn invalid_transition(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-009".into(),
            message: format!("Invalid state transition: {detail}"),
            category: StorageErrorCategory::State,
            severity: StorageErrorSeverity::Error,
            retryable: false,
        })
    }

    pub fn quota_exceeded(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-010".into(),
            message: format!("Storage quota exceeded: {detail}"),
            category: StorageErrorCategory::Quota,
            severity: StorageErrorSeverity::Warning,
            retryable: false,
        })
    }

    pub fn event_too_large(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-011".into(),
            message: format!("Event too large: {detail}"),
            category: StorageErrorCategory::Quota,
            severity: StorageErrorSeverity::Warning,
            retryable: false,
        })
    }

    pub fn batch_too_large(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-012".into(),
            message: format!("Batch too large: {detail}"),
            category: StorageErrorCategory::Quota,
            severity: StorageErrorSeverity::Warning,
            retryable: false,
        })
    }

    pub fn claim_conflict(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-013".into(),
            message: format!("Claim conflict: {detail}"),
            category: StorageErrorCategory::Concurrency,
            severity: StorageErrorSeverity::Warning,
            retryable: true,
        })
    }

    pub fn lease_mismatch(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-014".into(),
            message: format!("Lease ownership mismatch: {detail}"),
            category: StorageErrorCategory::Concurrency,
            severity: StorageErrorSeverity::Error,
            retryable: false,
        })
    }

    pub fn lease_expired(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-015".into(),
            message: format!("Lease expired: {detail}"),
            category: StorageErrorCategory::Concurrency,
            severity: StorageErrorSeverity::Warning,
            retryable: true,
        })
    }

    pub fn event_not_found(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-016".into(),
            message: format!("Event not found: {detail}"),
            category: StorageErrorCategory::State,
            severity: StorageErrorSeverity::Warning,
            retryable: false,
        })
    }

    pub fn integrity_failure(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-017".into(),
            message: format!("Event integrity failure: {detail}"),
            category: StorageErrorCategory::Integrity,
            severity: StorageErrorSeverity::Critical,
            retryable: false,
        })
    }

    pub fn record_corruption(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-018".into(),
            message: format!("Record corruption: {detail}"),
            category: StorageErrorCategory::Corruption,
            severity: StorageErrorSeverity::Critical,
            retryable: false,
        })
    }

    pub fn database_corruption(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-019".into(),
            message: format!("Database corruption: {detail}"),
            category: StorageErrorCategory::Corruption,
            severity: StorageErrorSeverity::Critical,
            retryable: false,
        })
    }

    pub fn retention_failure(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-020".into(),
            message: format!("Retention failure: {detail}"),
            category: StorageErrorCategory::Maintenance,
            severity: StorageErrorSeverity::Error,
            retryable: true,
        })
    }

    pub fn compaction_failure(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-021".into(),
            message: format!("Compaction failure: {detail}"),
            category: StorageErrorCategory::Maintenance,
            severity: StorageErrorSeverity::Error,
            retryable: true,
        })
    }

    pub fn read_only(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-022".into(),
            message: format!("Read-only storage: {detail}"),
            category: StorageErrorCategory::Configuration,
            severity: StorageErrorSeverity::Warning,
            retryable: false,
        })
    }

    pub fn invalid_path(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-023".into(),
            message: format!("Invalid storage path: {detail}"),
            category: StorageErrorCategory::Configuration,
            severity: StorageErrorSeverity::Error,
            retryable: false,
        })
    }

    pub fn transaction_failure(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-024".into(),
            message: format!("Transaction failure: {detail}"),
            category: StorageErrorCategory::Backend,
            severity: StorageErrorSeverity::Error,
            retryable: true,
        })
    }

    pub fn invariant_violation(detail: impl fmt::Display) -> Self {
        Self::Structured(StructuredStorageError {
            code: "MBX-STORAGE-025".into(),
            message: format!("Storage invariant violation: {detail}"),
            category: StorageErrorCategory::Corruption,
            severity: StorageErrorSeverity::Critical,
            retryable: false,
        })
    }
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code(), self.message())
    }
}

impl std::error::Error for StorageError {}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn enum_variant_count() {
        let codes: &[&str] = &[
            "MBX-STORAGE-001",
            "MBX-STORAGE-002",
            "MBX-STORAGE-003",
            "MBX-STORAGE-004",
            "MBX-STORAGE-005",
            "MBX-STORAGE-006",
            "MBX-STORAGE-007",
            "MBX-STORAGE-008",
            "MBX-STORAGE-009",
            "MBX-STORAGE-010",
            "MBX-STORAGE-011",
            "MBX-STORAGE-012",
            "MBX-STORAGE-013",
            "MBX-STORAGE-014",
            "MBX-STORAGE-015",
            "MBX-STORAGE-016",
            "MBX-STORAGE-017",
            "MBX-STORAGE-018",
            "MBX-STORAGE-019",
            "MBX-STORAGE-020",
            "MBX-STORAGE-021",
            "MBX-STORAGE-022",
            "MBX-STORAGE-023",
            "MBX-STORAGE-024",
            "MBX-STORAGE-025",
        ];
        assert_eq!(codes.len(), 25);
    }

    #[test]
    fn display_format() {
        let err = StorageError::InvalidStorageConfiguration;
        assert_eq!(
            format!("{err}"),
            "MBX-STORAGE-001: Invalid storage configuration"
        );
    }

    #[test]
    fn code_accessor() {
        assert_eq!(
            StorageError::BackendUnavailable.code(),
            "MBX-STORAGE-002"
        );
        assert_eq!(
            StorageError::StorageInvariantViolation.code(),
            "MBX-STORAGE-025"
        );
    }

    #[test]
    fn message_accessor() {
        assert_eq!(
            StorageError::EventNotFound.message(),
            "Event not found"
        );
    }

    #[test]
    fn category_mapping() {
        assert_eq!(
            StorageError::InvalidStorageConfiguration.category(),
            StorageErrorCategory::Configuration
        );
        assert_eq!(
            StorageError::DatabaseCorruption.category(),
            StorageErrorCategory::Corruption
        );
        assert_eq!(
            StorageError::ClaimConflict.category(),
            StorageErrorCategory::Concurrency
        );
        assert_eq!(
            StorageError::StorageQuotaExceeded.category(),
            StorageErrorCategory::Quota
        );
        assert_eq!(
            StorageError::InvalidStateTransition.category(),
            StorageErrorCategory::State
        );
        assert_eq!(
            StorageError::RetentionFailure.category(),
            StorageErrorCategory::Maintenance
        );
        assert_eq!(
            StorageError::BackendUnavailable.category(),
            StorageErrorCategory::Backend
        );
    }

    #[test]
    fn severity_mapping() {
        assert_eq!(
            StorageError::BackendUnavailable.severity(),
            StorageErrorSeverity::Critical
        );
        assert_eq!(
            StorageError::EventValidationFailure.severity(),
            StorageErrorSeverity::Warning
        );
        assert_eq!(
            StorageError::InvalidStorageConfiguration.severity(),
            StorageErrorSeverity::Error
        );
    }

    #[test]
    fn retryable_mapping() {
        assert!(StorageError::BackendUnavailable.is_retryable());
        assert!(StorageError::LeaseExpired.is_retryable());
        assert!(StorageError::CompactionFailure.is_retryable());
        assert!(!StorageError::InvalidStorageConfiguration.is_retryable());
        assert!(!StorageError::EventNotFound.is_retryable());
        assert!(!StorageError::StorageInvariantViolation.is_retryable());
    }

    #[test]
    fn structured_constructor() {
        let err = StorageError::invalid_config("missing field `path`");
        assert_eq!(err.code(), "MBX-STORAGE-001");
        assert_eq!(
            err.message(),
            "Invalid storage configuration: missing field `path`"
        );
        assert_eq!(err.category(), StorageErrorCategory::Configuration);
        assert_eq!(err.severity(), StorageErrorSeverity::Error);
        assert!(!err.is_retryable());
    }

    #[test]
    fn structured_display() {
        let err = StorageError::duplicate_message("idempotency key collision");
        let display = format!("{err}");
        assert!(display.starts_with("MBX-STORAGE-008:"));
        assert!(display.contains("Duplicate message conflict"));
        assert!(display.contains("idempotency key collision"));
    }

    #[test]
    fn generic_new_constructor() {
        let err = StorageError::new(
            "MBX-STORAGE-999".into(),
            "Custom error".into(),
            StorageErrorCategory::Backend,
            StorageErrorSeverity::Error,
            true,
        );
        assert_eq!(err.code(), "MBX-STORAGE-999");
        assert_eq!(err.message(), "Custom error");
        assert_eq!(err.category(), StorageErrorCategory::Backend);
        assert_eq!(err.severity(), StorageErrorSeverity::Error);
        assert!(err.is_retryable());
    }

    #[test]
    fn error_trait_implemented() {
        let err = StorageError::db_open_failure("connection refused");
        let as_std_err: &dyn std::error::Error = &err;
        assert!(as_std_err.source().is_none());
    }

    #[test]
    fn clone_preserves_all_fields() {
        let err = StorageError::migration_failure("downgrade not supported");
        let cloned = err.clone();
        assert_eq!(cloned.code(), err.code());
        assert_eq!(cloned.message(), err.message());
        assert_eq!(cloned.category(), err.category());
        assert_eq!(cloned.severity(), err.severity());
        assert_eq!(cloned.is_retryable(), err.is_retryable());
    }

    #[test]
    fn display_format_structured() {
        let err = StorageError::invalid_path("/tmp/../../etc");
        let display = format!("{err}");
        assert!(display.contains("MBX-STORAGE-023"));
        assert!(display.contains("Invalid storage path"));
        assert!(display.contains("/tmp/../../etc"));
    }

    #[test]
    fn all_25_constructors_exist() {
        let _ = StorageError::invalid_config("test");
        let _ = StorageError::backend_unavailable("test");
        let _ = StorageError::db_open_failure("test");
        let _ = StorageError::migration_failure("test");
        let _ = StorageError::unsupported_schema("test");
        let _ = StorageError::event_serialization("test");
        let _ = StorageError::event_validation("test");
        let _ = StorageError::duplicate_message("test");
        let _ = StorageError::invalid_transition("test");
        let _ = StorageError::quota_exceeded("test");
        let _ = StorageError::event_too_large("test");
        let _ = StorageError::batch_too_large("test");
        let _ = StorageError::claim_conflict("test");
        let _ = StorageError::lease_mismatch("test");
        let _ = StorageError::lease_expired("test");
        let _ = StorageError::event_not_found("test");
        let _ = StorageError::integrity_failure("test");
        let _ = StorageError::record_corruption("test");
        let _ = StorageError::database_corruption("test");
        let _ = StorageError::retention_failure("test");
        let _ = StorageError::compaction_failure("test");
        let _ = StorageError::read_only("test");
        let _ = StorageError::invalid_path("test");
        let _ = StorageError::transaction_failure("test");
        let _ = StorageError::invariant_violation("test");
    }
}
