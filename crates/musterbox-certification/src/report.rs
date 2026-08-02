//! Certification report rendering (Markdown).

use chrono::Utc;

use crate::matrix::CertificationMatrix;
use crate::runner::CertificationSummary;
use crate::verdict::{CertificationVerdict, TestStatus};

/// A complete certification report ready for rendering.
#[derive(Debug, Clone)]
pub struct CertificationReport {
    /// Human-readable title.
    pub title: String,
    /// Generation timestamp (RFC 3339).
    pub generated_at: String,
    /// SDK version under certification.
    pub sdk_version: String,
    /// The executed suite selector (`all`, `smoke`, or a category name).
    pub suite: String,
    /// The certification outcome.
    pub totals: CertificationSummary,
    /// The compatibility matrix for this run.
    pub matrix: CertificationMatrix,
}

impl CertificationReport {
    /// Creates a report from a run summary and its matrix.
    #[must_use]
    pub fn new(
        title: &str,
        suite: &str,
        sdk_version: &str,
        totals: CertificationSummary,
        matrix: CertificationMatrix,
    ) -> Self {
        Self {
            title: title.to_string(),
            generated_at: Utc::now().to_rfc3339(),
            sdk_version: sdk_version.to_string(),
            suite: suite.to_string(),
            totals,
            matrix,
        }
    }
}

/// Renders a compact totals line, e.g. `52 passed / 52 total`.
#[must_use]
pub fn render_totals(summary: &CertificationSummary) -> String {
    if summary.skipped > 0 || summary.errors > 0 || summary.failed > 0 {
        format!(
            "{} passed / {} total ({} failed, {} errored, {} skipped)",
            summary.passed, summary.total, summary.failed, summary.errors, summary.skipped
        )
    } else {
        format!("{} passed / {} total", summary.passed, summary.total)
    }
}

/// Renders the compatibility matrix as a Markdown section.
#[must_use]
pub fn matrix_section(matrix: &CertificationMatrix) -> String {
    let mut out = String::new();
    out.push_str("## Compatibility Matrix\n\n");

    out.push_str("| Contract | Value |\n|---|---|\n");
    out.push_str(&format!("| SDK version | `{}` |\n", matrix.sdk_version));
    out.push_str(&format!(
        "| Protocol version | `{}` |\n",
        matrix.protocol_version
    ));
    out.push_str(&format!(
        "| Configuration schema | `{}` |\n",
        matrix.config_schema_version
    ));
    out.push_str(&format!(
        "| FFI ABI version | `{}` |\n",
        matrix.ffi_abi_version
    ));
    out.push_str(&format!(
        "| Backend minimum | `{}` |\n",
        matrix.backend.minimum_version
    ));
    out.push_str(&format!(
        "| Backend protocols | `{}` |\n\n",
        matrix.backend.protocol_versions.join(", ")
    ));

    out.push_str("### Engines\n\n");
    out.push_str("| Engine | Minimum | Certified versions | Artifact |\n|---|---|---|---|\n");
    for (engine, entry) in &matrix.engines {
        let artifact = entry
            .package
            .as_ref()
            .or(entry.addon.as_ref())
            .map(|a| format!("`{a}`"))
            .unwrap_or_default();
        out.push_str(&format!(
            "| {engine} | `{}` | {} | {artifact} |\n",
            entry.minimum,
            entry
                .versions
                .iter()
                .map(|v| format!("`{v}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    out.push('\n');

    out.push_str("### Host platforms\n\n");
    out.push_str("| Platform | Architectures |\n|---|---|\n");
    for (platform, entry) in &matrix.platforms {
        out.push_str(&format!(
            "| {platform} | {} |\n",
            entry
                .architectures
                .iter()
                .map(|a| format!("`{a}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    out.push('\n');

    out.push_str("### Known limitations\n\n");
    for limitation in &matrix.known_limitations {
        out.push_str(&format!("- {limitation}\n"));
    }
    out.push('\n');

    out
}

/// Renders the full Markdown certification report.
#[must_use]
pub fn render_markdown_report(report: &CertificationReport) -> String {
    let summary = &report.totals;
    let verdict_str = match summary.verdict {
        CertificationVerdict::ProductionReady => "**PRODUCTION READY**",
        CertificationVerdict::NotReady => "**NOT READY**",
    };

    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", report.title));
    out.push_str(&format!("- Generated: `{}`\n", report.generated_at));
    out.push_str(&format!("- SDK version: `{}`\n", report.sdk_version));
    out.push_str(&format!("- Suite: `{}`\n", report.suite));
    out.push_str(&format!("- Verdict: {verdict_str}\n\n",));

    out.push_str("## Executive Summary\n\n");
    out.push_str(&format!(
        "The certification suite executed {} test(s) in {} ms. {}\n\n",
        summary.total,
        summary.duration_ms,
        render_totals(summary)
    ));

    out.push_str("## Results by category\n\n");
    out.push_str("| Category | Pass | Fail | Error | Skip |\n|---|---|---|---|---|\n");
    let mut categories: Vec<&str> = Vec::new();
    for result in &summary.results {
        if !categories.contains(&result.category.as_str()) {
            categories.push(result.category.as_str());
        }
    }
    for category in &categories {
        let results: Vec<_> = summary
            .results
            .iter()
            .filter(|r| &r.category == category)
            .collect();
        let passed = results.iter().filter(|r| r.status.is_pass()).count();
        let failed = results
            .iter()
            .filter(|r| r.status == TestStatus::Fail)
            .count();
        let errored = results
            .iter()
            .filter(|r| r.status == TestStatus::Error)
            .count();
        let skipped = results
            .iter()
            .filter(|r| r.status == TestStatus::Skip)
            .count();
        out.push_str(&format!(
            "| {category} | {passed} | {failed} | {errored} | {skipped} |\n"
        ));
    }
    out.push('\n');

    out.push_str("## Detailed results\n\n");
    out.push_str("| Test | Scenario | Status | Duration (ms) | Detail |\n|---|---|---|---|---|\n");
    for result in &summary.results {
        let detail = if result.message.len() > 120 {
            format!("{}...", &result.message[..117])
        } else {
            result.message.clone()
        };
        out.push_str(&format!(
            "| `{}` | {} | {} | {} | {} |\n",
            result.test_id, result.scenario, result.status, result.duration_ms, detail
        ));
    }
    out.push('\n');

    out.push_str(&matrix_section(&report.matrix));

    out.push_str("## Verdict\n\n");
    out.push_str(&format!("{verdict_str}\n\n"));

    out.push_str("## Sign-off\n\n");
    out.push_str("- Approved by: Certification pipeline\n");
    out.push_str(&format!("- Date: {}\n", report.generated_at));

    out
}
