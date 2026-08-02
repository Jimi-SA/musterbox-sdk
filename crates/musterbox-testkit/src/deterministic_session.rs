use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use musterbox_event_plane::SessionProvider;

#[derive(Debug, Clone)]
pub struct DeterministicSessionConfig {
    pub access_token: String,
    pub refresh_token: String,
    pub game_id: String,
    pub expires_in_ms: u64,
    pub auto_refresh: bool,
    pub simulate_failure: bool,
}

impl Default for DeterministicSessionConfig {
    fn default() -> Self {
        Self {
            access_token: "det-access-token".into(),
            refresh_token: "det-refresh-token".into(),
            game_id: "det-game-id".into(),
            expires_in_ms: 3600000,
            auto_refresh: true,
            simulate_failure: false,
        }
    }
}

pub struct DeterministicSession {
    config: DeterministicSessionConfig,
    authenticated: AtomicBool,
    expired: AtomicBool,
    access_token: Arc<Mutex<Option<String>>>,
    refresh_token: Arc<Mutex<Option<String>>>,
    auth_count: AtomicU64,
    refresh_count: AtomicU64,
}

impl DeterministicSession {
    pub fn new(config: DeterministicSessionConfig) -> Self {
        let authenticated = !config.simulate_failure;
        Self {
            access_token: Arc::new(Mutex::new(Some(config.access_token.clone()))),
            refresh_token: Arc::new(Mutex::new(Some(config.refresh_token.clone()))),
            authenticated: AtomicBool::new(authenticated),
            expired: AtomicBool::new(false),
            auth_count: AtomicU64::new(0),
            refresh_count: AtomicU64::new(0),
            config,
        }
    }

    pub fn default_config() -> Self {
        Self::new(DeterministicSessionConfig::default())
    }

    pub fn authenticate(&self) -> Result<(String, String), String> {
        if self.config.simulate_failure {
            return Err("authentication failed (simulated)".into());
        }
        self.authenticated.store(true, Ordering::SeqCst);
        self.expired.store(false, Ordering::SeqCst);
        self.auth_count.fetch_add(1, Ordering::SeqCst);
        *self.access_token.lock().unwrap() = Some(self.config.access_token.clone());
        *self.refresh_token.lock().unwrap() = Some(self.config.refresh_token.clone());
        Ok((
            self.config.access_token.clone(),
            self.config.refresh_token.clone(),
        ))
    }

    pub fn refresh(&self) -> Result<(String, String), String> {
        if self.config.simulate_failure {
            return Err("token refresh failed (simulated)".into());
        }
        if self.expired.load(Ordering::SeqCst) && !self.config.auto_refresh {
            return Err("token expired and auto-refresh is disabled".into());
        }
        self.refresh_count.fetch_add(1, Ordering::SeqCst);
        let new_access = format!("refreshed-{}", self.config.access_token);
        let new_refresh = format!("refreshed-{}", self.config.refresh_token);
        *self.access_token.lock().unwrap() = Some(new_access.clone());
        *self.refresh_token.lock().unwrap() = Some(new_refresh.clone());
        self.expired.store(false, Ordering::SeqCst);
        Ok((new_access, new_refresh))
    }

    pub fn is_authenticated(&self) -> bool {
        self.authenticated.load(Ordering::SeqCst) && !self.expired.load(Ordering::SeqCst)
    }

    pub fn access_token(&self) -> Option<String> {
        self.access_token.lock().unwrap().clone()
    }

    pub fn invalidate(&self) {
        self.authenticated.store(false, Ordering::SeqCst);
        *self.access_token.lock().unwrap() = None;
        *self.refresh_token.lock().unwrap() = None;
    }

    pub fn force_expiry(&self) {
        self.expired.store(true, Ordering::SeqCst);
    }

    pub fn auth_count(&self) -> u64 {
        self.auth_count.load(Ordering::SeqCst)
    }

    pub fn refresh_count(&self) -> u64 {
        self.refresh_count.load(Ordering::SeqCst)
    }
}

impl SessionProvider for DeterministicSession {
    fn access_token(&self) -> Option<String> {
        self.access_token()
    }

    fn has_valid_token(&self) -> bool {
        self.is_authenticated()
    }

    fn game_id(&self) -> &str {
        &self.config.game_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_session_is_authenticated() {
        let session = DeterministicSession::default_config();
        assert!(session.is_authenticated());
    }

    #[test]
    fn default_session_has_access_token() {
        let session = DeterministicSession::default_config();
        assert_eq!(session.access_token().as_deref(), Some("det-access-token"));
    }

    #[test]
    fn authenticate_returns_tokens() {
        let config = DeterministicSessionConfig {
            simulate_failure: false,
            ..DeterministicSessionConfig::default()
        };
        let session = DeterministicSession::new(config);
        let result = session.authenticate();
        assert!(result.is_ok());
        let (access, refresh) = result.unwrap();
        assert_eq!(access, "det-access-token");
        assert_eq!(refresh, "det-refresh-token");
    }

    #[test]
    fn authenticate_with_simulated_failure() {
        let config = DeterministicSessionConfig {
            simulate_failure: true,
            ..DeterministicSessionConfig::default()
        };
        let session = DeterministicSession::new(config);
        assert!(!session.is_authenticated());
        assert!(session.authenticate().is_err());
    }

    #[test]
    fn refresh_returns_new_tokens() {
        let session = DeterministicSession::default_config();
        let result = session.refresh();
        assert!(result.is_ok());
        let (access, refresh) = result.unwrap();
        assert!(access.starts_with("refreshed-"));
        assert!(refresh.starts_with("refreshed-"));
    }

    #[test]
    fn refresh_fails_when_simulating_failure() {
        let config = DeterministicSessionConfig {
            simulate_failure: true,
            ..DeterministicSessionConfig::default()
        };
        let session = DeterministicSession::new(config);
        assert!(session.refresh().is_err());
    }

    #[test]
    fn invalidate_clears_tokens_and_auth_state() {
        let session = DeterministicSession::default_config();
        assert!(session.is_authenticated());
        assert!(session.access_token().is_some());

        session.invalidate();
        assert!(!session.is_authenticated());
        assert!(session.access_token().is_none());
    }

    #[test]
    fn force_expiry_marks_tokens_expired() {
        let session = DeterministicSession::default_config();
        assert!(session.is_authenticated());

        session.force_expiry();
        assert!(!session.is_authenticated());
    }

    #[test]
    fn auth_counts_track_calls() {
        let session = DeterministicSession::default_config();
        assert_eq!(session.auth_count(), 0);
        session.authenticate().ok();
        assert_eq!(session.auth_count(), 1);
        session.authenticate().ok();
        assert_eq!(session.auth_count(), 2);
    }

    #[test]
    fn refresh_counts_track_calls() {
        let session = DeterministicSession::default_config();
        assert_eq!(session.refresh_count(), 0);
        session.refresh().ok();
        assert_eq!(session.refresh_count(), 1);
        session.refresh().ok();
        assert_eq!(session.refresh_count(), 2);
    }

    #[test]
    fn session_provider_trait_implementation() {
        let provider: Box<dyn SessionProvider> = Box::new(DeterministicSession::default_config());
        assert!(provider.has_valid_token());
        assert_eq!(provider.access_token().as_deref(), Some("det-access-token"));
    }
}
