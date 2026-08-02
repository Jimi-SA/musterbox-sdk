//! Certification verdict model.

use serde::{Deserialize, Serialize};

/// The status of a single certification test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestStatus {
    /// The test passed all assertions.
    Pass,
    /// The test failed one or more assertions.
    Fail,
    /// The test was skipped (not applicable to this environment).
    Skip,
    /// The test could not be executed (internal error).
    Error,
}

impl TestStatus {
    /// Returns true when the status is a terminal success.
    #[must_use]
    pub const fn is_pass(self) -> bool {
        matches!(self, Self::Pass)
    }

    /// Returns true when the status is a terminal failure.
    #[must_use]
    pub const fn is_fail(self) -> bool {
        matches!(self, Self::Fail | Self::Error)
    }
}

impl std::fmt::Display for TestStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pass => write!(f, "PASS"),
            Self::Fail => write!(f, "FAIL"),
            Self::Skip => write!(f, "SKIP"),
            Self::Error => write!(f, "ERROR"),
        }
    }
}

/// The production-readiness verdict derived from a certification run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CertificationVerdict {
    /// Every required gate passed; the SDK is suitable for distribution.
    #[serde(rename = "PRODUCTION READY")]
    ProductionReady,
    /// One or more tests failed or errored; further work is required.
    #[serde(rename = "NOT READY")]
    NotReady,
}

impl CertificationVerdict {
    /// Returns true when the verdict grants production release.
    #[must_use]
    pub const fn is_ready(self) -> bool {
        matches!(self, Self::ProductionReady)
    }
}

impl std::fmt::Display for CertificationVerdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ProductionReady => write!(f, "PRODUCTION READY"),
            Self::NotReady => write!(f, "NOT READY"),
        }
    }
}
