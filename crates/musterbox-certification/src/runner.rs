//! Certification test execution engine.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

use musterbox_diagnostics::bundle::DiagnosticBundle;

use crate::suite::{TestCategory, TestSpec};
use crate::verdict::{CertificationVerdict, TestStatus};

/// The result of a single certification test.
#[derive(Debug, Clone)]
pub struct CertificationResult {
    /// Test identifier, e.g. `NET-001`.
    pub test_id: String,
    /// Category name, e.g. `network`.
    pub category: String,
    /// Human-readable scenario description.
    pub scenario: String,
    /// Outcome of the test.
    pub status: TestStatus,
    /// Wall-clock execution time.
    pub duration_ms: u64,
    /// Pass message or failure reason.
    pub message: String,
    /// Diagnostic bundle captured for failed tests.
    pub diagnostics: Option<DiagnosticBundle>,
}

impl CertificationResult {
    /// Constructs a result from a boolean outcome.
    #[must_use]
    pub fn from_outcome(
        test_id: &str,
        category: &str,
        scenario: &str,
        duration_ms: u64,
        ok: bool,
        message: String,
    ) -> Self {
        let status = if ok {
            TestStatus::Pass
        } else {
            TestStatus::Fail
        };
        let diagnostics = if ok {
            None
        } else {
            Some(DiagnosticBundle::new(test_id))
        };
        Self {
            test_id: test_id.to_string(),
            category: category.to_string(),
            scenario: scenario.to_string(),
            status,
            duration_ms,
            message,
            diagnostics,
        }
    }
}

/// Aggregate statistics for a certification run.
#[derive(Debug, Clone)]
pub struct CertificationSummary {
    /// Total number of executed tests.
    pub total: usize,
    /// Number of passed tests.
    pub passed: usize,
    /// Number of failed tests.
    pub failed: usize,
    /// Number of skipped tests.
    pub skipped: usize,
    /// Number of tests that errored (panicked or could not run).
    pub errors: usize,
    /// Total wall-clock duration.
    pub duration_ms: u64,
    /// Individual test results.
    pub results: Vec<CertificationResult>,
    /// Derived production-readiness verdict.
    pub verdict: CertificationVerdict,
}

impl CertificationSummary {
    /// Derives the verdict from the result counts.
    #[must_use]
    pub fn verdict_for(passed: usize, failed: usize, errors: usize) -> CertificationVerdict {
        if failed == 0 && errors == 0 && passed > 0 {
            CertificationVerdict::ProductionReady
        } else {
            CertificationVerdict::NotReady
        }
    }
}

/// Executes the certification test suite deterministically.
#[derive(Default)]
pub struct CertificationRunner {
    suite: Vec<TestSpec>,
    results: Vec<CertificationResult>,
}

impl CertificationRunner {
    /// Creates a runner pre-loaded with the default certification suite.
    #[must_use]
    pub fn new() -> Self {
        let suite = crate::suite::default_suite();
        Self {
            suite,
            results: Vec::new(),
        }
    }

    /// Creates a runner with an explicit test suite.
    #[must_use]
    pub fn with_suite(suite: Vec<TestSpec>) -> Self {
        Self {
            suite,
            results: Vec::new(),
        }
    }

    /// The suite registered with this runner.
    #[must_use]
    pub fn suite(&self) -> &[TestSpec] {
        &self.suite
    }

    /// Results accumulated since the runner was created.
    #[must_use]
    pub fn results(&self) -> &[CertificationResult] {
        &self.results
    }

    /// Runs the full default suite.
    pub fn run_all(&mut self) -> CertificationSummary {
        let specs = self.suite.clone();
        let results = specs.iter().map(|s| self.run_spec(s)).collect();
        let summary = self.summarize(results);
        self.results = summary.results.clone();
        summary
    }

    /// Runs every test belonging to a category.
    pub fn run_category(&mut self, category: &str) -> CertificationSummary {
        let specs: Vec<TestSpec> = self
            .suite
            .iter()
            .filter(|s| s.category.name.eq_ignore_ascii_case(category))
            .cloned()
            .collect();
        let results = specs.iter().map(|s| self.run_spec(s)).collect();
        let summary = self.summarize(results);
        self.results = summary.results.clone();
        summary
    }

    /// Runs the fast smoke subset (one representative test per category).
    pub fn run_smoke(&mut self) -> CertificationSummary {
        let specs: Vec<TestSpec> = self.suite.iter().filter(|s| s.smoke).cloned().collect();
        let results = specs.iter().map(|s| self.run_spec(s)).collect();
        let summary = self.summarize(results);
        self.results = summary.results.clone();
        summary
    }

    /// Runs a single test by identifier.
    pub fn run_test(&mut self, test_id: &str) -> Option<CertificationResult> {
        let spec = self.suite.iter().find(|s| s.test_id == test_id)?.clone();
        Some(self.run_spec(&spec))
    }

    /// Returns the categories represented by the registered suite.
    #[must_use]
    pub fn categories(&self) -> Vec<TestCategory> {
        let mut seen: Vec<TestCategory> = Vec::new();
        for spec in &self.suite {
            if !seen.iter().any(|c| c.name == spec.category.name) {
                seen.push(spec.category.clone());
            }
        }
        seen
    }

    fn run_spec(&self, spec: &TestSpec) -> CertificationResult {
        let start = Instant::now();
        let outcome = catch_unwind(AssertUnwindSafe(spec.run));
        let duration_ms = start.elapsed().as_millis() as u64;
        match outcome {
            Ok(result) => result,
            Err(payload) => {
                let message = panic_message(&payload);
                CertificationResult {
                    test_id: spec.test_id.clone(),
                    category: spec.category.name.clone(),
                    scenario: spec.scenario.clone(),
                    status: TestStatus::Error,
                    duration_ms,
                    message: format!("test panicked: {message}"),
                    diagnostics: Some(DiagnosticBundle::new(&spec.test_id)),
                }
            }
        }
    }

    fn summarize(&self, results: Vec<CertificationResult>) -> CertificationSummary {
        let total = results.len();
        let passed = results.iter().filter(|r| r.status.is_pass()).count();
        let failed = results
            .iter()
            .filter(|r| r.status == TestStatus::Fail)
            .count();
        let skipped = results
            .iter()
            .filter(|r| r.status == TestStatus::Skip)
            .count();
        let errors = results
            .iter()
            .filter(|r| r.status == TestStatus::Error)
            .count();
        let duration_ms = results.iter().map(|r| r.duration_ms).sum();
        let verdict = CertificationSummary::verdict_for(passed, failed, errors);
        CertificationSummary {
            total,
            passed,
            failed,
            skipped,
            errors,
            duration_ms,
            results,
            verdict,
        }
    }
}

fn panic_message(payload: &Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic payload".to_string()
    }
}
