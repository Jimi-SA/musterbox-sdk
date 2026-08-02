//! `musterbox certify` — production certification and compatibility matrix.

#![allow(
    clippy::print_stdout,
    clippy::exit,
    clippy::unwrap_used,
    clippy::uninlined_format_args,
    clippy::too_many_lines
)]

use std::path::PathBuf;

use clap::Args;
use musterbox_certification::{
    CertificationReport, CertificationRunner, CertificationVerdict, generate_compatibility_matrix,
    render_markdown_report,
};

/// Arguments for the `certify` subcommand.
#[derive(Args)]
pub struct CertifyArgs {
    /// Suite to execute: `all` or `smoke`.
    #[arg(long, default_value = "all")]
    pub suite: String,
    /// Run a single certification category by name.
    #[arg(long)]
    pub category: Option<String>,
    /// Markdown report output path.
    #[arg(
        short,
        long,
        default_value = "reports/certification/CERTIFICATION_REPORT.md"
    )]
    pub output: PathBuf,
    /// Emit the certification summary as JSON on stdout.
    #[arg(long)]
    pub json: bool,
    /// Write the compatibility matrix to `compatibility-matrix.json`.
    #[arg(long)]
    pub matrix: bool,
    /// Print per-test results.
    #[arg(long)]
    pub verbose: bool,
}

/// Executes the certification suite and produces the acceptance artifacts.
pub fn cmd_certify(args: &CertifyArgs) {
    let started = std::time::Instant::now();
    let mut runner = CertificationRunner::new();
    let (summary, suite_selector) = if let Some(category) = &args.category {
        let summary = runner.run_category(category);
        if summary.total == 0 {
            println!("Error: unknown certification category: {category}");
            std::process::exit(1);
        }
        (summary, category.clone())
    } else {
        match args.suite.as_str() {
            "all" => (runner.run_all(), "all".to_string()),
            "smoke" => (runner.run_smoke(), "smoke".to_string()),
            other => {
                println!("Error: invalid --suite {other:?} (expected \"all\" or \"smoke\")");
                std::process::exit(1);
            }
        }
    };

    let sdk_version = musterbox_sdk::SDK_VERSION;
    let matrix = generate_compatibility_matrix(&summary, sdk_version);
    let report = CertificationReport::new(
        "MusterBox SDK — Production Certification",
        &suite_selector,
        sdk_version,
        summary.clone(),
        matrix,
    );

    if let Some(parent) = args.output.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                println!("Error creating report directory: {e}");
                std::process::exit(1);
            }
        }
    }
    let markdown = render_markdown_report(&report);
    if let Err(e) = std::fs::write(&args.output, markdown) {
        println!("Error writing report: {e}");
        std::process::exit(1);
    }

    if args.matrix {
        match serde_json::to_string_pretty(&report.matrix) {
            Ok(json) => {
                if let Err(e) = std::fs::write("compatibility-matrix.json", format!("{json}\n")) {
                    println!("Error writing compatibility matrix: {e}");
                    std::process::exit(1);
                }
            }
            Err(e) => {
                println!("Error serializing compatibility matrix: {e}");
                std::process::exit(1);
            }
        }
    }

    if args.json {
        let json_summary = serde_json::json!({
            "suite": suite_selector,
            "sdk_version": sdk_version,
            "total": summary.total,
            "passed": summary.passed,
            "failed": summary.failed,
            "errored": summary.errors,
            "skipped": summary.skipped,
            "duration_ms": summary.duration_ms,
            "verdict": match summary.verdict {
                CertificationVerdict::ProductionReady => "PRODUCTION READY",
                CertificationVerdict::NotReady => "NOT READY",
            },
            "matrix": report.matrix,
            "results": summary
                .results
                .iter()
                .map(|r| {
                    serde_json::json!({
                        "test_id": r.test_id,
                        "category": r.category,
                        "scenario": r.scenario,
                        "status": r.status.to_string(),
                        "duration_ms": r.duration_ms,
                        "message": r.message,
                    })
                })
                .collect::<Vec<_>>(),
        });
        println!("{}", serde_json::to_string_pretty(&json_summary).unwrap());
    }

    println!("Certification complete:");
    println!("  Suite:        {suite_selector}");
    println!(
        "  Tests:        {} executed, {} passed, {} failed, {} errored",
        summary.total, summary.passed, summary.failed, summary.errors
    );
    println!("  Duration:     {} ms", started.elapsed().as_millis());
    println!("  Report:       {}", args.output.display());
    if args.matrix {
        println!("  Matrix:       compatibility-matrix.json");
    }
    println!("  Verdict:      {}", summary.verdict);

    if args.verbose {
        println!();
        for result in &summary.results {
            println!(
                "  [{}] {:<9} {} ({:>4} ms) {}",
                result.category, result.status, result.test_id, result.duration_ms, result.scenario
            );
        }
    }

    if !summary.verdict.is_ready() {
        std::process::exit(1);
    }
}
