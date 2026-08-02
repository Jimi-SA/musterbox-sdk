use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub checks: Vec<DoctorCheck>,
    pub all_ok: bool,
    pub sdk_version: String,
    pub abi_version: String,
    pub protocol_version: String,
    pub recommendations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorCheck {
    pub name: String,
    pub status: CheckStatus,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Pass,
    Fail,
    Warn,
    Skip,
}

impl DoctorReport {
    pub fn new() -> Self {
        Self {
            checks: Vec::new(),
            all_ok: true,
            sdk_version: env!("CARGO_PKG_VERSION").to_string(),
            abi_version: "1.0.0".to_string(),
            protocol_version: "1.0".to_string(),
            recommendations: Vec::new(),
        }
    }

    pub fn add_check(&mut self, name: &str, status: CheckStatus, detail: &str) {
        if status != CheckStatus::Pass {
            self.all_ok = false;
        }
        self.checks.push(DoctorCheck {
            name: name.to_string(),
            status,
            detail: detail.to_string(),
        });
    }

    pub fn add_recommendation(&mut self, recommendation: &str) {
        self.recommendations.push(recommendation.to_string());
    }

    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }
}

impl Default for DoctorReport {
    fn default() -> Self {
        Self::new()
    }
}

pub fn check_rust_toolchain() -> Result<String, String> {
    let output = std::process::Command::new("rustc")
        .arg("--version")
        .output()
        .map_err(|e| format!("cannot run rustc: {e}"))?;

    if output.status.success() {
        let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(version)
    } else {
        Err("rustc not found or failed".to_string())
    }
}

pub fn check_cargo_workspace() -> bool {
    Path::new("Cargo.toml").exists()
}

pub fn check_config(config_path: &Path) -> Result<String, String> {
    if !config_path.exists() {
        return Err("config file not found".to_string());
    }
    let contents =
        std::fs::read_to_string(config_path).map_err(|e| format!("cannot read config: {e}"))?;
    Ok(contents)
}

pub fn check_native_libraries() -> Vec<String> {
    let libs = [
        "libmusterbox_ffi.dylib",
        "libmusterbox_ffi.so",
        "musterbox_ffi.dll",
        "libmusterbox_ffi.a",
    ];
    let mut found = Vec::new();
    for dir in &["target/debug", "target/release"] {
        for lib in &libs {
            let path = Path::new(dir).join(lib);
            if path.exists() {
                if let Ok(m) = std::fs::metadata(&path) {
                    found.push(format!("{} ({} bytes)", lib, m.len()));
                }
            }
        }
    }
    found
}

pub fn check_engine_detection() -> (bool, String) {
    let unity_paths = [
        "/Applications/Unity/Hub/Editor",
        "C:\\Program Files\\Unity\\Hub\\Editor",
        "/opt/unity",
    ];

    for path in &unity_paths {
        let p = Path::new(path);
        if p.exists() {
            if let Ok(entries) = std::fs::read_dir(p) {
                for entry in entries.flatten() {
                    if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name.starts_with(|c: char| c.is_ascii_digit()) {
                            return (true, format!("Unity {name}"));
                        }
                    }
                }
            }
        }
    }

    (false, "not detected".to_string())
}

pub fn run_doctor_checks(config_path: &Path, verbose: bool) -> DoctorReport {
    let mut report = DoctorReport::new();

    let rustc_result = check_rust_toolchain();
    match &rustc_result {
        Ok(ver) => {
            report.add_check("Rust toolchain", CheckStatus::Pass, ver);
        }
        Err(e) => {
            report.add_check("Rust toolchain", CheckStatus::Fail, e);
            report.add_recommendation("Install Rust from https://rustup.rs");
        }
    }

    if check_cargo_workspace() {
        report.add_check("Cargo workspace", CheckStatus::Pass, "found");
    } else {
        report.add_check("Cargo workspace", CheckStatus::Fail, "not found");
        report.add_recommendation("Run from workspace root directory");
    }

    match check_config(config_path) {
        Ok(_) => {
            report.add_check(
                "Configuration",
                CheckStatus::Pass,
                &config_path.display().to_string(),
            );
        }
        Err(e) => {
            report.add_check("Configuration", CheckStatus::Fail, &e);
            report.add_recommendation(&format!(
                "Create configuration file: {}",
                config_path.display()
            ));
        }
    }

    let libs = check_native_libraries();
    if libs.is_empty() {
        report.add_check(
            "Native libraries",
            CheckStatus::Warn,
            "not built (run `musterbox build`)",
        );
        report.add_recommendation("Run `musterbox build` to build native libraries");
    } else {
        report.add_check("Native libraries", CheckStatus::Pass, &libs.join(", "));
    }

    let (engine_found, engine_detail) = check_engine_detection();
    if engine_found {
        report.add_check("Engine detection", CheckStatus::Pass, &engine_detail);
    } else {
        report.add_check(
            "Engine detection",
            CheckStatus::Warn,
            "no Unity/Godot engine detected",
        );
    }

    if verbose {
        if let Ok(output) = std::process::Command::new("godot")
            .arg("--version")
            .output()
        {
            if output.status.success() {
                let ver = String::from_utf8_lossy(&output.stdout).trim().to_string();
                report.add_check("Godot", CheckStatus::Pass, &ver);
            }
        }
    }

    report
}
