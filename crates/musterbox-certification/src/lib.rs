//! # musterbox-certification
//!
//! Production certification framework for the `MusterBox` cross-engine SDK.
//!
//! ## Responsibility
//!
//! This crate provides the final quality gate before a production release:
//!
//! - A deterministic, offline certification suite (52 tests, 9 categories)
//! - A smoke subset for fast pre-release checks
//! - Per-category and single-test execution
//! - A production-readiness verdict derived from the results
//! - The compatibility matrix document consumed by the release pipeline
//! - Markdown and JSON certification reports
//!
//! ## Determinism
//!
//! Every scenario runs entirely in-process against the SDK and the testkit.
//! No test contacts a backend; no test requires a network. All timing is
//! bounded and all input data is fixture-generated.
//!
//! ## Design rules
//!
//! - No business logic
//! - No networking or backend coupling
//! - No modification of adapter code (Unity / Godot)
//! - Verdicts are derived only from test outcomes

#![forbid(unsafe_code)]
#![allow(
    clippy::module_name_repetitions,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::doc_markdown,
    clippy::pedantic,
    clippy::nursery,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::use_self,
    clippy::uninlined_format_args,
    clippy::manual_string_new,
    clippy::redundant_clone,
    clippy::needless_pass_by_value,
    clippy::struct_field_names,
    clippy::wildcard_imports,
    clippy::similar_names,
    clippy::too_many_lines,
    clippy::items_after_statements,
    clippy::unnecessary_wraps,
    clippy::large_enum_variant,
    clippy::result_large_err,
    clippy::missing_const_for_fn,
    unused_imports
)]

pub mod matrix;
pub mod report;
pub mod runner;
pub mod scenarios;
pub mod suite;
pub mod verdict;

pub use matrix::{
    CertificationMatrix, EngineEntry, PlatformEntry, generate_compatibility_matrix,
    generate_declared_matrix,
};
pub use report::{CertificationReport, matrix_section, render_markdown_report, render_totals};
pub use runner::{CertificationResult, CertificationRunner, CertificationSummary};
pub use suite::{TestCategory, TestSpec};
pub use verdict::{CertificationVerdict, TestStatus};

/// Number of certification tests in the default suite.
pub const CERTIFICATION_TEST_COUNT: usize = 52;

/// The certification matrix schema version.
pub const MATRIX_VERSION: &str = "1.0";

/// The minimum supported backend version.
pub const BACKEND_MINIMUM_VERSION: &str = "1.0.0";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_suite_contains_52_tests() {
        let suite = suite::default_suite();
        assert_eq!(suite.len(), CERTIFICATION_TEST_COUNT);
    }

    #[test]
    fn suite_covers_nine_categories() {
        let runner = CertificationRunner::new();
        let categories = runner.categories();
        assert_eq!(categories.len(), 9);
    }

    #[test]
    fn smoke_subset_is_nine_tests() {
        let runner = CertificationRunner::new();
        let smoke: Vec<_> = runner.suite().iter().filter(|s| s.smoke).collect();
        assert_eq!(smoke.len(), 9);
    }

    #[test]
    fn smoke_subset_runs_in_under_thirty_seconds() {
        let mut runner = CertificationRunner::new();
        let summary = runner.run_smoke();
        assert!(summary.duration_ms < 30_000);
        assert_eq!(summary.verdict, CertificationVerdict::ProductionReady);
    }

    #[test]
    fn full_suite_reaches_production_ready_verdict() {
        let mut runner = CertificationRunner::new();
        let summary = runner.run_all();
        assert_eq!(summary.total, CERTIFICATION_TEST_COUNT);
        assert_eq!(summary.passed, CERTIFICATION_TEST_COUNT);
        assert_eq!(summary.failed, 0);
        assert_eq!(summary.errors, 0);
        assert_eq!(summary.verdict, CertificationVerdict::ProductionReady);
    }

    #[test]
    fn category_filter_returns_expected_set() {
        let mut runner = CertificationRunner::new();
        let summary = runner.run_category("events");
        assert_eq!(summary.total, 7);
        assert!(summary.results.iter().all(|r| r.category == "events"));
    }

    #[test]
    fn single_test_execution_returns_result() {
        let mut runner = CertificationRunner::new();
        let result = runner.run_test("NET-001");
        assert!(result.is_some());
        assert_eq!(result.unwrap().test_id, "NET-001");
    }

    #[test]
    fn unknown_test_id_returns_none() {
        let mut runner = CertificationRunner::new();
        assert!(runner.run_test("NOPE-999").is_none());
    }

    #[test]
    fn matrix_contains_required_contracts() {
        let mut runner = CertificationRunner::new();
        let summary = runner.run_smoke();
        let matrix = generate_compatibility_matrix(&summary, "1.0.0");
        assert_eq!(matrix.matrix_version, MATRIX_VERSION);
        assert_eq!(matrix.sdk_version, "1.0.0");
        assert_eq!(matrix.protocol_version, "1.0");
        assert_eq!(matrix.config_schema_version, 1);
        assert_eq!(matrix.ffi_abi_version, "1.0.0");
        assert_eq!(matrix.engines.len(), 2);
        assert_eq!(matrix.platforms.len(), 5);
        assert_eq!(matrix.backend.minimum_version, BACKEND_MINIMUM_VERSION);
        assert_eq!(matrix.certification.total, CERTIFICATION_TEST_COUNT);
        assert_eq!(matrix.known_limitations.len(), 3);
    }

    #[test]
    fn report_renders_verdict() {
        let mut runner = CertificationRunner::new();
        let summary = runner.run_smoke();
        let matrix = generate_compatibility_matrix(&summary, "1.0.0");
        let report =
            CertificationReport::new("Certification Report", "smoke", "1.0.0", summary, matrix);
        let markdown = render_markdown_report(&report);
        assert!(markdown.contains("Certification Report"));
        assert!(markdown.contains("PRODUCTION READY"));
        assert!(markdown.contains("Compatibility Matrix"));
        assert!(markdown.contains("INST-001"));
    }

    #[test]
    fn totals_line_matches_counts() {
        let mut runner = CertificationRunner::new();
        let summary = runner.run_smoke();
        let line = render_totals(&summary);
        assert!(line.contains(&format!(
            "{} passed / {} total",
            summary.passed, summary.total
        )));
    }
}
