use crate::LogLevel;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::SystemTime;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogRecord {
    pub timestamp: String,
    pub level: String,
    pub target: String,
    pub message: String,
    pub fields: HashMap<String, String>,
    pub thread_id: Option<String>,
    pub file: Option<String>,
    pub line: Option<u32>,
}

impl LogRecord {
    pub fn new(level: &LogLevel, target: &str, message: &str) -> Self {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        Self {
            timestamp: format!("{:.3}", now),
            level: level.to_string(),
            target: target.to_string(),
            message: message.to_string(),
            fields: HashMap::new(),
            thread_id: None,
            file: None,
            line: None,
        }
    }

    pub fn with_field(mut self, key: &str, value: &str) -> Self {
        self.fields.insert(key.to_string(), value.to_string());
        self
    }

    pub fn with_location(mut self, file: &str, line: u32) -> Self {
        self.file = Some(file.to_string());
        self.line = Some(line);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogSink {
    pub records: Vec<LogRecord>,
    pub max_records: usize,
    pub level: LogLevel,
}

impl Default for LogSink {
    fn default() -> Self {
        Self {
            records: Vec::with_capacity(1000),
            max_records: 10_000,
            level: LogLevel::Info,
        }
    }
}

impl LogSink {
    pub fn new(level: LogLevel) -> Self {
        Self {
            records: Vec::with_capacity(1000),
            max_records: 10_000,
            level,
        }
    }

    pub fn push(&mut self, record: LogRecord) {
        if self.records.len() >= self.max_records {
            self.records.remove(0);
        }
        self.records.push(record);
    }

    pub fn drain(&mut self) -> Vec<LogRecord> {
        std::mem::take(&mut self.records)
    }

    pub fn search(&self, query: &str) -> Vec<&LogRecord> {
        let q = query.to_lowercase();
        self.records
            .iter()
            .filter(|r| {
                r.message.to_lowercase().contains(&q)
                    || r.target.to_lowercase().contains(&q)
                    || r.level.to_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn filter_by_level(&self, level: &LogLevel) -> Vec<&LogRecord> {
        let min: u8 = match level {
            LogLevel::Trace => 0,
            LogLevel::Debug => 1,
            LogLevel::Info => 2,
            LogLevel::Warn => 3,
            LogLevel::Error => 4,
        };
        self.records
            .iter()
            .filter(|r| {
                let lvl = match r.level.as_str() {
                    "trace" => 0,
                    "debug" => 1,
                    "info" => 2,
                    "warn" => 3,
                    "error" => 4,
                    _ => 2,
                };
                lvl >= min
            })
            .collect()
    }

    pub fn clear(&mut self) {
        self.records.clear();
    }
}
