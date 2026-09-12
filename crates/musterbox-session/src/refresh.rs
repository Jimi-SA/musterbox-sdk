use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use std::sync::Mutex;

use crate::credentials::SessionCredentials;
use crate::error::{SessionError, SessionErrorCode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshResult {
    Completed,
    AlreadyInProgress,
    Failed(SessionError),
}

pub trait TokenRefresher: Send + Sync {
    fn refresh_token(
        &self,
        refresh_token: &str,
        game_id: &str,
    ) -> Result<SessionCredentials, SessionError>;
}

pub struct RefreshCoordinator {
    in_progress: AtomicBool,
    refreshed: Arc<Mutex<Option<SessionCredentials>>>,
}

impl RefreshCoordinator {
    pub fn new() -> Self {
        Self {
            in_progress: AtomicBool::new(false),
            refreshed: Arc::new(Mutex::new(None)),
        }
    }

    pub fn try_start(&self) -> bool {
        self.in_progress
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    pub fn complete(&self, creds: Option<SessionCredentials>) {
        self.in_progress.store(false, Ordering::SeqCst);
        if let Some(c) = creds {
            if let Ok(mut guard) = self.refreshed.lock() {
                *guard = Some(c);
            }
        }
    }

    pub fn latest(&self) -> Option<SessionCredentials> {
        self.refreshed.lock().map(|g| g.clone()).unwrap_or(None)
    }

    /// Run a refresh outside the calling async context.
    ///
    /// Native-only: it uses a tokio blocking pool. Browser runtimes drive
    /// refresh with their own async executor instead.
    #[cfg(feature = "native")]
    pub async fn refresh_async(
        &self,
        current: &SessionCredentials,
        refresher: Arc<dyn TokenRefresher>,
    ) -> RefreshResult {
        if !self.try_start() {
            return RefreshResult::AlreadyInProgress;
        }

        let result = tokio::task::spawn_blocking({
            let refresh_token = current.refresh_token.clone();
            let game_id = current.game_id.clone();
            let refresher = Arc::clone(&refresher);
            move || refresher.refresh_token(&refresh_token, &game_id)
        })
        .await;

        match result {
            Ok(Ok(new_creds)) => {
                self.complete(Some(new_creds.clone()));
                RefreshResult::Completed
            }
            Ok(Err(e)) => {
                self.complete(None);
                RefreshResult::Failed(e)
            }
            Err(join_err) => {
                self.complete(None);
                RefreshResult::Failed(SessionError::new(
                    SessionErrorCode::RefreshFailedTransient,
                    format!("refresh task panicked: {join_err}"),
                ))
            }
        }
    }

    pub fn should_refresh(&self, credentials: &SessionCredentials, threshold_pct: u8) -> bool {
        credentials.should_refresh(threshold_pct)
    }
}

impl Default for RefreshCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

pub struct MockTokenRefresher {
    pub success: bool,
    pub delay_ms: u64,
}

impl MockTokenRefresher {
    pub fn new(success: bool) -> Self {
        Self {
            success,
            delay_ms: 0,
        }
    }

    #[must_use]
    pub fn with_delay(mut self, ms: u64) -> Self {
        self.delay_ms = ms;
        self
    }
}

impl TokenRefresher for MockTokenRefresher {
    fn refresh_token(
        &self,
        refresh_token: &str,
        game_id: &str,
    ) -> Result<SessionCredentials, SessionError> {
        if self.delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(self.delay_ms));
        }

        if self.success {
            Ok(SessionCredentials::new(
                format!("new-access-{refresh_token}"),
                format!("new-refresh-{refresh_token}"),
                None,
                game_id.to_string(),
                300_000,
                3_600_000,
            ))
        } else {
            Err(SessionError::new(
                SessionErrorCode::RefreshFailed,
                "mock refresh failure",
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_creds() -> SessionCredentials {
        SessionCredentials::new(
            "access-token".into(),
            "refresh-token".into(),
            None,
            "game-1".into(),
            300_000,
            3_600_000,
        )
    }

    #[test]
    fn deduplicates_concurrent_refresh() {
        let coordinator = RefreshCoordinator::new();
        assert!(coordinator.try_start());
        assert!(!coordinator.try_start());
        coordinator.complete(None);
        assert!(coordinator.try_start());
    }

    #[cfg(feature = "native")]
    #[tokio::test]
    async fn successful_refresh() {
        let coordinator = RefreshCoordinator::new();
        let creds = sample_creds();
        let refresher = MockTokenRefresher::new(true);

        let result = coordinator.refresh_async(&creds, Arc::new(refresher)).await;
        assert_eq!(result, RefreshResult::Completed);

        let latest = coordinator.latest();
        assert!(latest.is_some());
        assert!(latest.unwrap().access_token.starts_with("new-access-"));
    }

    #[cfg(feature = "native")]
    #[tokio::test]
    async fn failed_refresh_returns_error() {
        let coordinator = RefreshCoordinator::new();
        let creds = sample_creds();
        let refresher = MockTokenRefresher::new(false);

        let result = coordinator.refresh_async(&creds, Arc::new(refresher)).await;
        assert!(matches!(result, RefreshResult::Failed(_)));
    }

    #[cfg(feature = "native")]
    #[tokio::test]
    async fn concurrent_refresh_deduplicated() {
        let coordinator = Arc::new(RefreshCoordinator::new());
        let creds = sample_creds();
        let creds2 = creds.clone();

        let c1 = Arc::clone(&coordinator);
        let h1 = tokio::spawn(async move {
            c1.refresh_async(&creds, Arc::new(MockTokenRefresher::new(true)))
                .await
        });

        let c2 = Arc::clone(&coordinator);
        let h2 = tokio::spawn(async move {
            c2.refresh_async(&creds2, Arc::new(MockTokenRefresher::new(true)))
                .await
        });

        let (r1, r2) = tokio::join!(h1, h2);
        let results = vec![r1.unwrap(), r2.unwrap()];
        let completed = results
            .iter()
            .filter(|r| matches!(r, RefreshResult::Completed))
            .count();
        let already = results
            .iter()
            .filter(|r| matches!(r, RefreshResult::AlreadyInProgress))
            .count();
        assert_eq!(completed, 1);
        assert_eq!(already, 1);
    }
}
