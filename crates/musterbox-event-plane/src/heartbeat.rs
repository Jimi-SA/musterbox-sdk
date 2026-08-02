use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::sync::Notify;

use crate::error::{WsError, WsErrorCode};

#[derive(Debug, Clone)]
pub struct HeartbeatConfig {
    pub interval: Duration,
    pub timeout: Duration,
    pub max_missed: u32,
}

impl HeartbeatConfig {
    pub fn new(interval_ms: u64, timeout_ms: u64) -> Self {
        Self {
            interval: Duration::from_millis(interval_ms),
            timeout: Duration::from_millis(timeout_ms),
            max_missed: 3,
        }
    }
}

impl Default for HeartbeatConfig {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(30),
            timeout: Duration::from_secs(10),
            max_missed: 3,
        }
    }
}

pub struct HeartbeatMonitor {
    missed_pongs: Arc<AtomicU64>,
    last_pong: Arc<AtomicU64>,
    notify: Arc<Notify>,
    config: HeartbeatConfig,
}

impl HeartbeatMonitor {
    pub fn new(config: HeartbeatConfig) -> Self {
        Self {
            missed_pongs: Arc::new(AtomicU64::new(0)),
            last_pong: Arc::new(AtomicU64::new(0)),
            notify: Arc::new(Notify::new()),
            config,
        }
    }

    pub fn record_pong(&self) {
        self.missed_pongs.store(0, Ordering::SeqCst);
        self.last_pong.store(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            Ordering::SeqCst,
        );
        self.notify.notify_one();
    }

    pub fn missed_count(&self) -> u64 {
        self.missed_pongs.load(Ordering::SeqCst)
    }

    pub fn is_healthy(&self) -> bool {
        self.missed_pongs.load(Ordering::SeqCst) < u64::from(self.config.max_missed)
    }

    pub fn check_timeout(&self) -> Result<(), WsError> {
        let missed = self.missed_pongs.fetch_add(1, Ordering::SeqCst) + 1;
        if missed > u64::from(self.config.max_missed) {
            return Err(WsError::new(
                WsErrorCode::HeartbeatTimeout,
                format!(
                    "missed {} consecutive heartbeats (max: {})",
                    missed, self.config.max_missed
                ),
            ));
        }
        Ok(())
    }

    pub fn config(&self) -> &HeartbeatConfig {
        &self.config
    }

    pub fn notifier(&self) -> Arc<Notify> {
        Arc::clone(&self.notify)
    }

    pub fn missed_pongs_arc(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.missed_pongs)
    }

    pub fn last_pong_arc(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.last_pong)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_is_healthy() {
        let monitor = HeartbeatMonitor::new(HeartbeatConfig::default());
        assert!(monitor.is_healthy());
        assert_eq!(monitor.missed_count(), 0);
    }

    #[test]
    fn pong_resets_missed_count() {
        let monitor = HeartbeatMonitor::new(HeartbeatConfig::default());
        monitor.missed_pongs.store(2, Ordering::SeqCst);
        monitor.record_pong();
        assert_eq!(monitor.missed_count(), 0);
    }

    #[test]
    fn timeout_after_max_missed() {
        let monitor = HeartbeatMonitor::new(HeartbeatConfig {
            max_missed: 2,
            ..HeartbeatConfig::default()
        });
        assert!(monitor.check_timeout().is_ok()); // 1
        assert!(monitor.check_timeout().is_ok()); // 2
        assert!(monitor.check_timeout().is_err()); // 3 = fail
    }

    #[test]
    fn not_healthy_after_timeout() {
        let monitor = HeartbeatMonitor::new(HeartbeatConfig {
            max_missed: 1,
            ..HeartbeatConfig::default()
        });
        let _ = monitor.check_timeout();
        assert!(!monitor.is_healthy());
    }
}
