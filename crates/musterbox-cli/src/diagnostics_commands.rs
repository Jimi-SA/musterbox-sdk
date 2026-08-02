#![allow(
    clippy::match_same_arms,
    clippy::uninlined_format_args,
    clippy::print_stdout,
    clippy::exit,
    clippy::unwrap_used
)]

use std::path::PathBuf;

use clap::{Args, Subcommand};

use musterbox_diagnostics::LogLevel;
use musterbox_diagnostics::bundle::DiagnosticBundle;
use musterbox_diagnostics::health::{FileSystemCheck, HealthChecker, HealthStatus, SdkHealthCheck};
use musterbox_diagnostics::logging::LogSink;
use musterbox_diagnostics::metrics::MetricsRegistry;

#[derive(Subcommand)]
pub enum DiagnosticsAction {
    /// Generate a diagnostic bundle
    Generate(GenerateBundleArgs),
    /// Run health checks
    Health(HealthArgs),
}

#[derive(Args)]
pub struct GenerateBundleArgs {
    #[arg(short, long, default_value = "target/diagnostics")]
    pub output: PathBuf,
    #[arg(long)]
    pub include_logs: bool,
    #[arg(long)]
    pub include_metrics: bool,
    #[arg(long)]
    pub include_files: Vec<String>,
}

#[derive(Args)]
pub struct HealthArgs {
    #[arg(long)]
    pub json: bool,
    #[arg(long)]
    pub check: Vec<String>,
    #[arg(long)]
    pub watch: bool,
}

pub fn cmd_diagnostics_generate(args: &GenerateBundleArgs) {
    let output_dir = &args.output;

    let bundle_id = format!("gen-{}", chrono::Utc::now().format("%Y%m%d%H%M%S"));

    let mut bundle = DiagnosticBundle::new(&bundle_id);

    let files_count = args.include_files.len();
    for file_path in &args.include_files {
        match std::fs::read_to_string(file_path) {
            Ok(content) => {
                bundle = bundle.with_file(file_path, &content);
            }
            Err(e) => {
                println!("  Warning: could not read {}: {e}", file_path);
            }
        }
    }

    let log_count = if args.include_logs {
        let mut log_sink = LogSink::new(LogLevel::Debug);
        log_sink.push(musterbox_diagnostics::logging::LogRecord::new(
            &LogLevel::Info,
            "musterbox-cli",
            "Diagnostic bundle generated via CLI",
        ));
        let count = log_sink.records.len();
        bundle = bundle.with_logs(&log_sink);
        count
    } else {
        0
    };

    let metric_count = if args.include_metrics {
        let registry = MetricsRegistry::new();
        let snapshot = registry.snapshot();
        let count = snapshot.counters.len() + snapshot.gauges.len() + snapshot.histograms.len();
        bundle = bundle.with_metrics(snapshot);
        count
    } else {
        0
    };

    let mut checker = HealthChecker::new();
    checker.register(Box::new(FileSystemCheck::new(
        "filesystem",
        vec!["Cargo.toml".to_string(), "musterbox.toml".to_string()],
    )));
    checker.register(Box::new(SdkHealthCheck::new("sdk")));
    let health_report = checker.run_all();
    let checks_count = health_report.checks.len();
    bundle = bundle.with_health(health_report);

    match bundle.save(output_dir) {
        Ok(path) => {
            println!("Diagnostic Bundle Summary:");
            println!("  Checks:        {checks_count}");
            println!("  Files:         {files_count}");
            println!("  Log records:   {log_count}");
            println!("  Metrics:       {metric_count}");
            println!();
            println!("Saved to: {}", path.display());
        }
        Err(e) => {
            println!("Error: failed to save bundle: {e}");
            std::process::exit(1);
        }
    }
}

pub fn cmd_diagnostics_health(args: &HealthArgs) {
    let mut checker = HealthChecker::new();
    checker.register(Box::new(FileSystemCheck::new(
        "filesystem",
        vec!["Cargo.toml".to_string(), "musterbox.toml".to_string()],
    )));
    checker.register(Box::new(SdkHealthCheck::new("sdk")));

    if args.watch {
        println!("Health Check Watch Mode — Ctrl+C to stop");
        println!();
        loop {
            run_health_checks(&checker, args.json, &args.check);
            println!();
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
    } else {
        run_health_checks(&checker, args.json, &args.check);
    }
}

fn run_health_checks(checker: &HealthChecker, json_output: bool, filter_checks: &[String]) {
    let report = checker.run_all();

    let checks: Vec<_> = if filter_checks.is_empty() {
        report.checks.iter().collect()
    } else {
        report
            .checks
            .iter()
            .filter(|c| filter_checks.iter().any(|f| f == &c.name))
            .collect()
    };

    if json_output {
        let filtered = musterbox_diagnostics::health::HealthReport::new(
            checks.iter().map(|c| (*c).clone()).collect(),
        );
        println!("{}", filtered.json());
    } else {
        println!("Health Check Results:");
        println!();
        for check in &checks {
            let status_icon = match check.status {
                HealthStatus::Healthy => "PASS",
                HealthStatus::Degraded => "DEGRADED",
                HealthStatus::Unhealthy => "FAIL",
            };
            let message = check.message.as_deref().unwrap_or("ok");
            println!("  {:<20} [{status_icon}] {}", check.name, message);
        }
        println!();

        let overall = if checks.iter().any(|c| c.status == HealthStatus::Unhealthy) {
            "UNHEALTHY"
        } else if checks.iter().any(|c| c.status == HealthStatus::Degraded) {
            "DEGRADED"
        } else {
            "HEALTHY"
        };
        println!("  Overall status: {overall}");

        if overall == "UNHEALTHY" {
            std::process::exit(1);
        }
    }
}
