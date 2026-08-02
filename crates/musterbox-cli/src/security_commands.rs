#![allow(
    clippy::match_same_arms,
    clippy::uninlined_format_args,
    clippy::print_stdout,
    clippy::exit,
    clippy::unwrap_used
)]

use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Subcommand)]
pub enum SecurityAction {
    /// Run security audit (secrets, licenses, advisories)
    Audit(AuditArgs),
    /// Generate SBOM
    Sbom(SbomArgs),
}

#[derive(Args)]
pub struct AuditArgs {
    #[arg(long)]
    pub json: bool,
    #[arg(long)]
    pub checks: Vec<String>,
    #[arg(long)]
    pub verbose: bool,
}

#[derive(Args)]
pub struct SbomArgs {
    #[arg(short, long, default_value = "target/musterbox-sdk-sbom.spdx.json")]
    pub output: PathBuf,
    #[arg(short, long, default_value = "spdx")]
    pub format: String,
}

pub fn cmd_security_audit(args: &AuditArgs) {
    let check_list = if args.checks.is_empty() {
        vec![
            "secrets".to_string(),
            "licenses".to_string(),
            "advisories".to_string(),
            "binaries".to_string(),
        ]
    } else {
        args.checks.clone()
    };

    let mut results: Vec<serde_json::Value> = Vec::new();
    let mut any_failed = false;

    for check in &check_list {
        let (passed, output) = match check.as_str() {
            "secrets" => run_script_check("bash", &["scripts/check-secrets.sh"]),
            "licenses" => run_script_check("bash", &["scripts/check-licenses.sh"]),
            "advisories" => run_cargo_audit(),
            "binaries" => run_script_check("bash", &["scripts/inspect-binaries.sh"]),
            _ => {
                println!("  Unknown check: {check}, skipping");
                continue;
            }
        };

        if !passed {
            any_failed = true;
        }

        if args.verbose {
            println!("  {check}:");
            for line in output.lines() {
                println!("    {line}");
            }
        }

        results.push(serde_json::json!({
            "check": check,
            "passed": passed,
            "output": output,
        }));
    }

    if args.json {
        let report = serde_json::json!({
            "audit": {
                "checks": results,
                "all_passed": !any_failed,
            }
        });
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
    } else {
        println!("Security Audit Results:");
        println!();
        for r in &results {
            let status = if r["passed"].as_bool().unwrap_or(false) {
                "PASS"
            } else {
                "FAIL"
            };
            println!("  {:<20} [{status}]", r["check"].as_str().unwrap_or("?"));
        }
        println!();
        if any_failed {
            println!("  Some checks failed.");
            std::process::exit(1);
        } else {
            println!("  All checks passed.");
        }
    }
}

fn run_script_check(cmd: &str, args: &[&str]) -> (bool, String) {
    match std::process::Command::new(cmd).args(args).output() {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let combined = if stderr.is_empty() {
                stdout
            } else {
                format!("{stdout}\n{stderr}")
            };
            (output.status.success(), combined)
        }
        Err(e) => (false, format!("error running {cmd}: {e}")),
    }
}

fn run_cargo_audit() -> (bool, String) {
    match std::process::Command::new("cargo").args(["audit"]).output() {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let combined = if stderr.is_empty() {
                stdout
            } else {
                format!("{stdout}\n{stderr}")
            };
            (output.status.success(), combined)
        }
        Err(e) => (false, format!("cargo audit not available: {e}")),
    }
}

pub fn cmd_security_sbom(args: &SbomArgs) {
    let output_path = &args.output;

    if args.format != "spdx" {
        println!("Error: only 'spdx' format is currently supported");
        std::process::exit(1);
    }

    let script_result = std::process::Command::new("bash")
        .args(["scripts/generate-sbom.sh", &output_path.to_string_lossy()])
        .output();

    match script_result {
        Ok(out) if out.status.success() => {
            println!("SBOM generated via scripts/generate-sbom.sh");
        }
        _ => {
            println!("Script not available, generating minimal SBOM from Cargo.lock");

            let cargo_lock_content = match std::fs::read_to_string("Cargo.lock") {
                Ok(c) => c,
                Err(e) => {
                    println!("Error: cannot read Cargo.lock: {e}");
                    std::process::exit(1);
                }
            };

            let lock_value: toml::Value = match toml::from_str(&cargo_lock_content) {
                Ok(v) => v,
                Err(e) => {
                    println!("Error: cannot parse Cargo.lock: {e}");
                    std::process::exit(1);
                }
            };

            let packages = lock_value
                .get("package")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|p| {
                            let name = p.get("name").and_then(|n| n.as_str())?;
                            let version = p.get("version").and_then(|v| v.as_str())?;
                            Some((name.to_string(), version.to_string()))
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();

            let spdx_doc = generate_spdx_json(&packages);

            if let Some(parent) = output_path.parent() {
                std::fs::create_dir_all(parent).unwrap_or_else(|e| {
                    println!("Error: cannot create output directory: {e}");
                    std::process::exit(1);
                });
            }

            match std::fs::write(output_path, &spdx_doc) {
                Ok(()) => {
                    println!("SBOM written to {}", output_path.display());
                    println!("  Packages: {}", packages.len());
                    println!("  Format:   SPDX 2.3");
                    println!("  Name:     musterbox-sdk-sbom");
                }
                Err(e) => {
                    println!("Error: cannot write SBOM: {e}");
                    std::process::exit(1);
                }
            }
        }
    }
}

fn generate_spdx_json(packages: &[(String, String)]) -> String {
    let mut spdx_packages: Vec<serde_json::Value> = Vec::new();

    for (i, (name, version)) in packages.iter().enumerate() {
        spdx_packages.push(serde_json::json!({
            "SPDXID": format!("SPDXRef-Package-{}", i + 1),
            "name": name,
            "versionInfo": version,
            "supplier": "NOASSERTION",
            "downloadLocation": "NOASSERTION",
            "licenseConcluded": "NOASSERTION",
            "licenseDeclared": "NOASSERTION",
            "copyrightText": "NOASSERTION",
        }));
    }

    let doc = serde_json::json!({
        "spdxVersion": "SPDX-2.3",
        "dataLicense": "CC0-1.0",
        "SPDXID": "SPDXRef-DOCUMENT",
        "name": "musterbox-sdk-sbom",
        "creationInfo": {
            "created": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            "creators": [
                "Tool: musterbox-cli"
            ],
        },
        "packages": spdx_packages,
        "relationships": [],
    });

    serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".to_string())
}
