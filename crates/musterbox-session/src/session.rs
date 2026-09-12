use std::sync::Arc;

use crate::credential_store::CredentialStore;
use crate::credentials::SessionCredentials;
use crate::error::{SessionError, SessionErrorCode};
use crate::redact::redact_token;
use crate::refresh::{RefreshCoordinator, RefreshResult, TokenRefresher};

pub struct SessionManager {
    store: Arc<dyn CredentialStore>,
    _refresh_coordinator: Arc<RefreshCoordinator>,
    pub game_id: String,
    threshold_pct: u8,
}

impl SessionManager {
    pub fn new(store: Arc<dyn CredentialStore>, game_id: String, threshold_pct: u8) -> Self {
        Self {
            store,
            _refresh_coordinator: Arc::new(RefreshCoordinator::new()),
            game_id,
            threshold_pct: threshold_pct.clamp(10, 95),
        }
    }

    pub fn authenticate(
        &self,
        access_token: String,
        refresh_token: String,
        resume_token: Option<String>,
        access_token_lifetime_ms: u64,
        refresh_token_lifetime_ms: u64,
    ) -> Result<SessionCredentials, SessionError> {
        let creds = SessionCredentials::new(
            access_token,
            refresh_token,
            resume_token,
            self.game_id.clone(),
            access_token_lifetime_ms,
            refresh_token_lifetime_ms,
        );
        self.store.store(&creds)?;
        Ok(creds)
    }

    pub fn credentials(&self) -> Result<Option<SessionCredentials>, SessionError> {
        self.store.load()
    }

    /// Store pre-built credentials, typically issued by a backend
    /// [`crate::auth::Authenticator`]. The session identifier and expiries
    /// are taken from `credentials` verbatim.
    pub fn store_credentials(&self, credentials: &SessionCredentials) -> Result<(), SessionError> {
        if credentials.game_id != self.game_id {
            return Err(SessionError::new(
                SessionErrorCode::ScopeMismatch,
                format!(
                    "credentials for game {:?} cannot be stored in session for game {:?}",
                    credentials.game_id, self.game_id
                ),
            ));
        }
        self.store.store(credentials)
    }

    /// The configured refresh threshold, in percent of token lifetime.
    #[must_use]
    pub const fn threshold_pct(&self) -> u8 {
        self.threshold_pct
    }

    pub fn access_token(&self) -> Result<Option<String>, SessionError> {
        Ok(self.store.load()?.map(|c| c.access_token))
    }

    pub fn has_valid_access_token(&self) -> bool {
        self.store
            .load()
            .ok()
            .flatten()
            .is_some_and(|c| !c.access_token_expired())
    }

    pub fn should_refresh(&self) -> Result<bool, SessionError> {
        Ok(self
            .store
            .load()?
            .is_some_and(|c| c.should_refresh(self.threshold_pct)))
    }

    pub fn refresh(&self, refresher: &dyn TokenRefresher) -> Result<RefreshResult, SessionError> {
        let creds = self.store.load()?.ok_or_else(|| {
            SessionError::new(
                SessionErrorCode::CredentialsNotFound,
                "no credentials to refresh",
            )
        })?;

        if creds.refresh_token_expired() {
            return Err(SessionError::new(
                SessionErrorCode::TokenExpired,
                "refresh token has expired, re-authentication required",
            ));
        }

        let result = refresher.refresh_token(&creds.refresh_token, &self.game_id);
        match result {
            Ok(new_creds) => {
                self.store.store(&new_creds)?;
                Ok(RefreshResult::Completed)
            }
            Err(e) => Ok(RefreshResult::Failed(e)),
        }
    }

    pub fn logout(&self) -> Result<(), SessionError> {
        self.store.clear()
    }

    pub fn handle_revocation(&self) -> Result<(), SessionError> {
        self.store.clear()
    }

    pub fn store_debug_info(&self) -> String {
        match self.store.load() {
            Ok(Some(creds)) => {
                let safe = creds.debug_safe();
                format!(
                    "session_id={} game_id={} access_token={} expires_at={}",
                    safe.session_id,
                    safe.game_id,
                    redact_token(&safe.access_token.to_string()),
                    safe.access_token_expires_at_ms,
                )
            }
            Ok(None) => "no active session".to_string(),
            Err(e) => format!("session error: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credential_store::InMemoryCredentialStore;
    use crate::refresh::MockTokenRefresher;
    use uuid::Uuid;

    fn make_manager() -> SessionManager {
        SessionManager::new(
            Arc::new(InMemoryCredentialStore::new()),
            "game-1".into(),
            80,
        )
    }

    #[test]
    fn authenticate_and_retrieve() {
        let mgr = make_manager();
        let creds = mgr
            .authenticate(
                "access-123".into(),
                "refresh-456".into(),
                None,
                300_000,
                3_600_000,
            )
            .unwrap();
        assert_eq!(creds.game_id, "game-1");

        let loaded = mgr.credentials().unwrap().expect("should exist");
        assert_eq!(loaded.access_token, "access-123");
    }

    #[test]
    fn has_valid_access_token() {
        let mgr = make_manager();
        assert!(!mgr.has_valid_access_token());

        mgr.authenticate(
            "access-123".into(),
            "refresh-456".into(),
            None,
            300_000,
            3_600_000,
        )
        .unwrap();
        assert!(mgr.has_valid_access_token());
    }

    #[test]
    fn logout_clears_credentials() {
        let mgr = make_manager();
        mgr.authenticate(
            "access-123".into(),
            "refresh-456".into(),
            None,
            300_000,
            3_600_000,
        )
        .unwrap();
        assert!(mgr.has_valid_access_token());
        mgr.logout().unwrap();
        assert!(!mgr.has_valid_access_token());
    }

    #[test]
    fn should_refresh_after_threshold() {
        let mgr = make_manager();
        mgr.authenticate("access".into(), "refresh".into(), None, 10, 3_600_000)
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(mgr.should_refresh().unwrap_or(false));
    }

    #[test]
    fn refresh_updates_credentials() {
        let mgr = make_manager();
        mgr.authenticate(
            "old-access".into(),
            "refresh-token".into(),
            None,
            300_000,
            3_600_000,
        )
        .unwrap();

        let refresher = MockTokenRefresher::new(true);
        let result = mgr.refresh(&refresher).unwrap();
        assert_eq!(result, RefreshResult::Completed);

        let creds = mgr.credentials().unwrap().expect("should exist");
        assert!(creds.access_token.starts_with("new-access-"));
    }

    #[test]
    fn refresh_with_expired_refresh_token_fails() {
        let mgr = make_manager();
        mgr.authenticate("access".into(), "refresh".into(), None, 100, 100)
            .unwrap();

        std::thread::sleep(std::time::Duration::from_millis(150));

        let refresher = MockTokenRefresher::new(true);
        let result = mgr.refresh(&refresher);
        match result {
            Err(e) => assert_eq!(e.code, SessionErrorCode::TokenExpired),
            _ => panic!("expected TokenExpired error"),
        }
    }

    #[test]
    fn revocation_clears_credentials() {
        let mgr = make_manager();
        mgr.authenticate("access".into(), "refresh".into(), None, 300_000, 3_600_000)
            .unwrap();
        mgr.handle_revocation().unwrap();
        assert!(!mgr.has_valid_access_token());
    }

    #[test]
    fn debug_info_without_session() {
        let mgr = make_manager();
        let info = mgr.store_debug_info();
        assert_eq!(info, "no active session");
    }

    #[test]
    fn store_credentials_preserves_session_id_and_expiry() {
        let mgr = make_manager();
        let session_id = Uuid::new_v4();
        let creds = SessionCredentials {
            access_token: "backend-access".into(),
            refresh_token: "backend-refresh".into(),
            resume_token: None,
            game_id: "game-1".into(),
            session_id,
            issued_at_ms: 1_000,
            access_token_expires_at_ms: 1_000 + 300_000,
            refresh_token_expires_at_ms: 1_000 + 3_600_000,
        };
        mgr.store_credentials(&creds).unwrap();
        let loaded = mgr.credentials().unwrap().expect("stored");
        assert_eq!(loaded.session_id, session_id);
        assert_eq!(
            loaded.access_token_expires_at_ms,
            creds.access_token_expires_at_ms
        );
    }

    #[test]
    fn store_credentials_rejects_scope_mismatch() {
        let mgr = make_manager();
        let creds = SessionCredentials::new(
            "a".into(),
            "b".into(),
            None,
            "other-game".into(),
            300_000,
            3_600_000,
        );
        let result = mgr.store_credentials(&creds);
        assert_eq!(result.unwrap_err().code, SessionErrorCode::ScopeMismatch);
    }

    #[test]
    fn threshold_pct_is_accessible() {
        let mgr = make_manager();
        assert_eq!(mgr.threshold_pct(), 80);
    }
}
