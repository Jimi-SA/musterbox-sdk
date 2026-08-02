use crate::health::HealthReport;
use crate::logging::LogSink;
use crate::metrics::MetricSnapshot;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticBundle {
    pub id: String,
    pub created_at: String,
    pub sdk_version: String,
    pub system_info: SystemInfo,
    pub health: Option<HealthReport>,
    pub metrics: Option<MetricSnapshot>,
    pub logs: Vec<crate::logging::LogRecord>,
    pub environment: HashMap<String, String>,
    pub files: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemInfo {
    pub os: String,
    pub os_version: String,
    pub kernel: String,
    pub architecture: String,
    pub hostname: String,
    pub cpus: u32,
    pub memory_total_mb: u64,
    pub memory_used_mb: u64,
    pub rust_version: String,
    pub cargo_version: String,
}

impl DiagnosticBundle {
    pub fn new(id: &str) -> Self {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);

        Self {
            id: id.to_string(),
            created_at: format!("{:.3}", now),
            sdk_version: env!("CARGO_PKG_VERSION").to_string(),
            system_info: collect_system_info(),
            health: None,
            metrics: None,
            logs: Vec::new(),
            environment: collect_environment(),
            files: HashMap::new(),
        }
    }

    pub fn with_health(mut self, report: HealthReport) -> Self {
        self.health = Some(report);
        self
    }

    pub fn with_metrics(mut self, metrics: MetricSnapshot) -> Self {
        self.metrics = Some(metrics);
        self
    }

    pub fn with_logs(mut self, log_sink: &LogSink) -> Self {
        self.logs = log_sink.records.clone();
        self
    }

    pub fn with_file(mut self, path: &str, content: &str) -> Self {
        self.files.insert(path.to_string(), content.to_string());
        self
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn save(&self, output_dir: &std::path::Path) -> Result<PathBuf, BundleError> {
        std::fs::create_dir_all(output_dir).map_err(|e| BundleError::Io(e.to_string()))?;
        let filename = format!("diagnostic-bundle-{}.json", self.id);
        let path = output_dir.join(&filename);
        let json = self.to_json();
        std::fs::write(&path, &json).map_err(|e| BundleError::Io(e.to_string()))?;
        Ok(path)
    }
}

fn collect_system_info() -> SystemInfo {
    SystemInfo {
        os: std::env::consts::OS.to_string(),
        os_version: std::env::consts::FAMILY.to_string(),
        kernel: String::new(),
        architecture: std::env::consts::ARCH.to_string(),
        hostname: std::env::var("HOSTNAME")
            .or_else(|_| std::env::var("COMPUTERNAME"))
            .unwrap_or_default(),
        cpus: num_cpus() as u32,
        memory_total_mb: 0,
        memory_used_mb: 0,
        rust_version: String::new(),
        cargo_version: String::new(),
    }
}

fn collect_environment() -> HashMap<String, String> {
    let mut env = HashMap::new();
    for (key, value) in std::env::vars() {
        if should_redact_env_var(&key) {
            env.insert(key, "***REDACTED***".to_string());
        } else {
            env.insert(key, value);
        }
    }
    env
}

fn should_redact_env_var(key: &str) -> bool {
    let lower = key.to_lowercase();
    lower.contains("token")
        || lower.contains("secret")
        || lower.contains("password")
        || lower.contains("key")
        || lower.contains("credential")
        || lower.contains("auth")
}

fn num_cpus() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}

#[derive(Debug)]
pub enum BundleError {
    Io(String),
}

impl std::fmt::Display for BundleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BundleError::Io(msg) => write!(f, "IO error: {msg}"),
        }
    }
}

impl std::error::Error for BundleError {}
