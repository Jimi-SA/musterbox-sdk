use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricSnapshot {
    pub counters: HashMap<String, u64>,
    pub gauges: HashMap<String, f64>,
    pub histograms: HashMap<String, HistogramSummary>,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistogramSummary {
    pub count: u64,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
}

#[derive(Debug)]
pub struct MetricsRegistry {
    counters: HashMap<String, Arc<AtomicU64>>,
    gauges: HashMap<String, Arc<std::sync::Mutex<f64>>>,
    histograms: HashMap<String, Arc<std::sync::Mutex<Vec<f64>>>>,
    max_histogram_buckets: usize,
}

impl Default for MetricsRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl MetricsRegistry {
    pub fn new() -> Self {
        Self {
            counters: HashMap::new(),
            gauges: HashMap::new(),
            histograms: HashMap::new(),
            max_histogram_buckets: 1000,
        }
    }

    pub fn counter(&mut self, name: &str) -> Arc<AtomicU64> {
        self.counters
            .entry(name.to_string())
            .or_insert_with(|| Arc::new(AtomicU64::new(0)))
            .clone()
    }

    pub fn gauge(&mut self, name: &str) -> Arc<std::sync::Mutex<f64>> {
        self.gauges
            .entry(name.to_string())
            .or_insert_with(|| Arc::new(std::sync::Mutex::new(0.0)))
            .clone()
    }

    pub fn histogram(&mut self, name: &str) -> Arc<std::sync::Mutex<Vec<f64>>> {
        let max = self.max_histogram_buckets;
        self.histograms
            .entry(name.to_string())
            .or_insert_with(|| Arc::new(std::sync::Mutex::new(Vec::with_capacity(max))))
            .clone()
    }

    pub fn increment_counter(&self, name: &str, delta: u64) {
        if let Some(c) = self.counters.get(name) {
            c.fetch_add(delta, Ordering::Relaxed);
        }
    }

    pub fn set_gauge(&self, name: &str, value: f64) {
        if let Some(g) = self.gauges.get(name) {
            if let Ok(mut guard) = g.lock() {
                *guard = value;
            }
        }
    }

    pub fn record_histogram(&self, name: &str, value: f64) {
        if let Some(h) = self.histograms.get(name) {
            if let Ok(mut guard) = h.lock() {
                if guard.len() < self.max_histogram_buckets {
                    guard.push(value);
                }
            }
        }
    }

    pub fn snapshot(&self) -> MetricSnapshot {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        let counters = self
            .counters
            .iter()
            .map(|(k, v)| (k.clone(), v.load(Ordering::Relaxed)))
            .collect();
        let gauges = self
            .gauges
            .iter()
            .map(|(k, v)| {
                let val = v.lock().map(|g| *g).unwrap_or(0.0);
                (k.clone(), val)
            })
            .collect();
        let histograms = self
            .histograms
            .iter()
            .map(|(k, v)| {
                let summary = v
                    .lock()
                    .map(|guard| compute_histogram_summary(&guard))
                    .unwrap_or(HistogramSummary {
                        count: 0,
                        min: 0.0,
                        max: 0.0,
                        mean: 0.0,
                        p50: 0.0,
                        p95: 0.0,
                        p99: 0.0,
                    });
                (k.clone(), summary)
            })
            .collect();

        MetricSnapshot {
            counters,
            gauges,
            histograms,
            timestamp: format!("{:.3}", now),
        }
    }
}

fn compute_histogram_summary(values: &[f64]) -> HistogramSummary {
    if values.is_empty() {
        return HistogramSummary {
            count: 0,
            min: 0.0,
            max: 0.0,
            mean: 0.0,
            p50: 0.0,
            p95: 0.0,
            p99: 0.0,
        };
    }

    let mut sorted: Vec<f64> = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let len = sorted.len();
    let sum: f64 = sorted.iter().sum();

    HistogramSummary {
        count: len as u64,
        min: sorted.first().copied().unwrap_or(0.0),
        max: sorted.last().copied().unwrap_or(0.0),
        mean: sum / len as f64,
        p50: percentile(&sorted, 50.0),
        p95: percentile(&sorted, 95.0),
        p99: percentile(&sorted, 99.0),
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((p / 100.0) * (sorted.len() as f64 - 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}
