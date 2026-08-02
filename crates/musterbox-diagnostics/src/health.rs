use serde::{Deserialize, Serialize};
use std::time::SystemTime;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheck {
    pub name: String,
    pub status: HealthStatus,
    pub message: Option<String>,
    pub checked_at: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthReport {
    pub overall: HealthStatus,
    pub checks: Vec<HealthCheck>,
    pub timestamp: String,
}

impl HealthReport {
    pub fn new(checks: Vec<HealthCheck>) -> Self {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);

        let overall = if checks.iter().any(|c| c.status == HealthStatus::Unhealthy) {
            HealthStatus::Unhealthy
        } else if checks.iter().any(|c| c.status == HealthStatus::Degraded) {
            HealthStatus::Degraded
        } else {
            HealthStatus::Healthy
        };

        Self {
            overall,
            checks,
            timestamp: format!("{:.3}", now),
        }
    }

    pub fn is_healthy(&self) -> bool {
        self.overall == HealthStatus::Healthy
    }

    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }
}

pub struct HealthChecker {
    checks: Vec<Box<dyn Check>>,
}

impl Default for HealthChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl HealthChecker {
    pub fn new() -> Self {
        Self { checks: Vec::new() }
    }

    pub fn register(&mut self, check: Box<dyn Check>) {
        self.checks.push(check);
    }

    pub fn run_all(&self) -> HealthReport {
        let checks: Vec<HealthCheck> = self.checks.iter().map(|c| c.run()).collect();
        HealthReport::new(checks)
    }
}

pub trait Check: Send + Sync {
    fn name(&self) -> &str;
    fn run(&self) -> HealthCheck;
}

pub struct FileSystemCheck {
    name: String,
    paths: Vec<String>,
}

impl FileSystemCheck {
    pub fn new(name: &str, paths: Vec<String>) -> Self {
        Self {
            name: name.to_string(),
            paths,
        }
    }
}

impl Check for FileSystemCheck {
    fn name(&self) -> &str {
        &self.name
    }

    fn run(&self) -> HealthCheck {
        let start = SystemTime::now();
        let mut issues: Vec<String> = Vec::new();

        for path in &self.paths {
            let p = std::path::Path::new(path);
            if !p.exists() {
                issues.push(format!("path not found: {path}"));
            } else if let Ok(m) = std::fs::metadata(p) {
                if m.permissions().readonly() {
                    issues.push(format!("path is read-only: {path}"));
                }
            }
        }

        let elapsed = start.elapsed().map(|d| d.as_millis() as u64).unwrap_or(0);

        if issues.is_empty() {
            HealthCheck {
                name: self.name.clone(),
                status: HealthStatus::Healthy,
                message: None,
                checked_at: format!("{}", chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ")),
                duration_ms: elapsed,
            }
        } else {
            HealthCheck {
                name: self.name.clone(),
                status: HealthStatus::Degraded,
                message: Some(issues.join("; ")),
                checked_at: format!("{}", chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ")),
                duration_ms: elapsed,
            }
        }
    }
}

pub struct SdkHealthCheck {
    name: String,
}

impl SdkHealthCheck {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
        }
    }
}

impl Check for SdkHealthCheck {
    fn name(&self) -> &str {
        &self.name
    }

    fn run(&self) -> HealthCheck {
        let start = SystemTime::now();

        let status = if crate::doctor::check_rust_toolchain().is_ok()
            && std::path::Path::new("Cargo.toml").exists()
        {
            HealthStatus::Healthy
        } else {
            HealthStatus::Degraded
        };

        let elapsed = start.elapsed().map(|d| d.as_millis() as u64).unwrap_or(0);

        let msg = if status == HealthStatus::Healthy {
            None
        } else {
            Some("Rust toolchain or workspace root issue".to_string())
        };

        HealthCheck {
            name: self.name.clone(),
            status,
            message: msg,
            checked_at: format!("{}", chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ")),
            duration_ms: elapsed,
        }
    }
}
