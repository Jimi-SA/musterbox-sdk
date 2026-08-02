//! SESS-001..006 — session and authentication scenarios.

use std::sync::Arc;

use musterbox_session::refresh::{MockTokenRefresher, RefreshResult};
use musterbox_session::{
    EphemeralCredentialStore, InMemoryCredentialStore, RefreshCoordinator, SessionManager,
};

use crate::scenarios::cert;

fn manager() -> SessionManager {
    SessionManager::new(
        Arc::new(InMemoryCredentialStore::new()),
        "cert-game".to_string(),
        80,
    )
}

/// SESS-001 — A session can be established and remains usable.
pub(crate) fn session_lifecycle() -> crate::runner::CertificationResult {
    cert(
        "SESS-001",
        "session",
        "Session establishment and retrieval",
        || {
            let mgr = manager();
            if mgr.has_valid_access_token() {
                return Err("fresh session manager must not be authenticated".into());
            }
            mgr.authenticate(
                "access-1".into(),
                "refresh-1".into(),
                None,
                300_000,
                3_600_000,
            )
            .map_err(|e| format!("authenticate failed: {e}"))?;
            if !mgr.has_valid_access_token() {
                return Err("no valid access token after authenticate".into());
            }
            let creds = mgr
                .credentials()
                .map_err(|e| format!("credentials failed: {e}"))?
                .ok_or("credentials returned None after authenticate")?;
            if creds.access_token != "access-1" {
                return Err("stored access token does not match".into());
            }
            if mgr.game_id != "cert-game" {
                return Err("game_id does not match".into());
            }
            Ok("authenticated and credentials retrievable".into())
        },
    )
}

/// SESS-002 — Token refresh replaces expired credentials.
pub(crate) fn refresh_updates_credentials() -> crate::runner::CertificationResult {
    cert(
        "SESS-002",
        "session",
        "Refresh replaces expired credentials",
        || {
            let mgr = manager();
            mgr.authenticate(
                "old-access".into(),
                "refresh-token".into(),
                None,
                50,
                3_600_000,
            )
            .map_err(|e| format!("authenticate failed: {e}"))?;
            std::thread::sleep(std::time::Duration::from_millis(60));
            if !mgr
                .should_refresh()
                .map_err(|e| format!("should_refresh failed: {e}"))?
            {
                return Err("should_refresh returned false past the threshold".into());
            }
            let refresher = MockTokenRefresher::new(true);
            let result = mgr
                .refresh(&refresher)
                .map_err(|e| format!("refresh failed: {e}"))?;
            if result != RefreshResult::Completed {
                return Err("refresh did not complete".into());
            }
            let creds = mgr
                .credentials()
                .map_err(|e| format!("credentials failed: {e}"))?
                .ok_or("no credentials after refresh")?;
            if !creds.access_token.starts_with("new-access-") {
                return Err("access token was not replaced by the refresh".into());
            }
            Ok("credentials replaced by refreshed token".into())
        },
    )
}

/// SESS-003 — The refresh coordinator prevents concurrent refreshes.
pub(crate) fn refresh_single_flight() -> crate::runner::CertificationResult {
    cert(
        "SESS-003",
        "session",
        "Refresh coordinator is single-flight",
        || {
            let coordinator = RefreshCoordinator::new();
            if !coordinator.try_start() {
                return Err("first try_start must succeed".into());
            }
            if coordinator.try_start() {
                return Err("concurrent refresh was allowed".into());
            }
            coordinator.complete(None);
            if !coordinator.try_start() {
                return Err("try_start must succeed after complete".into());
            }
            coordinator.complete(None);
            Ok("no concurrent refresh; lock released on completion".into())
        },
    )
}

/// SESS-004 — Logout and revocation clear all credentials.
pub(crate) fn logout_revokes() -> crate::runner::CertificationResult {
    cert(
        "SESS-004",
        "session",
        "Logout and revocation clear session",
        || {
            let mgr = manager();
            mgr.authenticate("access".into(), "refresh".into(), None, 300_000, 3_600_000)
                .map_err(|e| format!("authenticate failed: {e}"))?;
            if !mgr.has_valid_access_token() {
                return Err("expected an active session".into());
            }
            mgr.logout().map_err(|e| format!("logout failed: {e}"))?;
            if mgr.has_valid_access_token() {
                return Err("logout did not clear credentials".into());
            }
            mgr.authenticate("access".into(), "refresh".into(), None, 300_000, 3_600_000)
                .map_err(|e| format!("re-authenticate failed: {e}"))?;
            mgr.handle_revocation()
                .map_err(|e| format!("revocation failed: {e}"))?;
            if mgr.has_valid_access_token() {
                return Err("revocation did not clear credentials".into());
            }
            Ok("logout and revocation both cleared the session".into())
        },
    )
}

/// SESS-005 — Expired tokens are detected and rejected.
pub(crate) fn token_expiry_detection() -> crate::runner::CertificationResult {
    cert(
        "SESS-005",
        "session",
        "Expired tokens detected and rejected",
        || {
            let mgr = manager();
            mgr.authenticate(
                "short-lived".into(),
                "also-short-lived".into(),
                None,
                100,
                100,
            )
            .map_err(|e| format!("authenticate failed: {e}"))?;
            std::thread::sleep(std::time::Duration::from_millis(150));
            if mgr.has_valid_access_token() {
                return Err("expired access token still considered valid".into());
            }
            let creds = mgr
                .credentials()
                .map_err(|e| format!("credentials failed: {e}"))?
                .ok_or("no credentials present")?;
            if !creds.access_token_expired() {
                return Err("access_token_expired returned false".into());
            }
            let refresher = MockTokenRefresher::new(true);
            match mgr.refresh(&refresher) {
                Err(e) => {
                    if e.code != musterbox_session::SessionErrorCode::TokenExpired {
                        return Err(format!("expected TokenExpired, got {:?}", e.code));
                    }
                }
                Ok(_) => return Err("refresh with expired refresh token succeeded".into()),
            }
            Ok("expiry detected; refresh rejected with TokenExpired".into())
        },
    )
}

/// SESS-006 — Debug output redacts credential material.
pub(crate) fn credential_redaction() -> crate::runner::CertificationResult {
    cert(
        "SESS-006",
        "session",
        "Credential material redacted in debug output",
        || {
            let mgr = SessionManager::new(
                Arc::new(EphemeralCredentialStore::new()),
                "cert-game".to_string(),
                80,
            );
            mgr.authenticate(
                "access-token-abc123".into(),
                "refresh-token-xyz789".into(),
                None,
                300_000,
                3_600_000,
            )
            .map_err(|e| format!("authenticate failed: {e}"))?;
            let debug = mgr.store_debug_info();
            if debug.contains("access-token-abc123") {
                return Err("access token leaked into debug output".into());
            }
            if debug.contains("refresh-token-xyz789") {
                return Err("refresh token leaked into debug output".into());
            }
            Ok("debug output does not contain raw credentials".into())
        },
    )
}
