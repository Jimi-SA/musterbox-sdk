//! Edge-case verification — musterbox-session (15 tests).

use std::sync::Arc;

use musterbox_session::{
    EphemeralCredentialStore, RedactedToken, SessionCredentials, SessionErrorCode, SessionManager,
    redact::is_sensitive_field, redact::redact_token,
    refresh::{MockTokenRefresher, RefreshResult},
};

fn manager() -> SessionManager {
    let store: Arc<EphemeralCredentialStore> = Arc::new(EphemeralCredentialStore::new());
    SessionManager::new(store, "game-1".into(), 50)
}

fn creds() -> SessionCredentials {
    SessionCredentials::new(
        "access-token".into(),
        "refresh-token".into(),
        None,
        "game-1".into(),
        3_600_000,
        86_400_000,
    )
}

#[test]
fn authenticate_stores_and_returns() {
    let m = manager();
    let c = m
        .authenticate("a".into(), "r".into(), None, 3_600_000, 86_400_000)
        .unwrap();
    assert_eq!(c.game_id, "game-1");
    assert_eq!(c.access_token, "a");
    let loaded = m.credentials().unwrap().unwrap();
    assert_eq!(loaded.session_id, c.session_id);
}

#[test]
fn access_token_roundtrip() {
    let m = manager();
    m.authenticate("tok".into(), "ref".into(), Some("resume".into()), 1_000_000, 1_000_000).unwrap();
    assert_eq!(m.access_token().unwrap().as_deref(), Some("tok"));
}

#[test]
fn has_valid_access_token() {
    let m = manager();
    assert!(!m.has_valid_access_token());
    m.authenticate("a".into(), "r".into(), None, 60_000, 60_000).unwrap();
    assert!(m.has_valid_access_token());
}

#[test]
fn logout_clears_credentials() {
    let m = manager();
    m.authenticate("a".into(), "r".into(), None, 60_000, 60_000).unwrap();
    m.logout().unwrap();
    assert!(!m.has_valid_access_token());
}

#[test]
fn refresh_with_mock_success() {
    let m = manager();
    m.authenticate("a".into(), "r".into(), None, 60_000, 60_000).unwrap();
    let refresher = MockTokenRefresher::new(true);
    let result = m.refresh(&refresher).unwrap();
    assert!(matches!(result, RefreshResult::Completed));
    assert!(m.has_valid_access_token());
}

#[test]
fn refresh_with_mock_failure() {
    let m = manager();
    m.authenticate("a".into(), "r".into(), None, 60_000, 60_000).unwrap();
    let refresher = MockTokenRefresher::new(false);
    let result = m.refresh(&refresher).unwrap();
    assert!(matches!(result, RefreshResult::Failed(_)));
}

#[test]
fn refresh_before_auth_is_error() {
    let m = manager();
    let refresher = MockTokenRefresher::new(true);
    let err = m.refresh(&refresher).unwrap_err();
    assert_eq!(err.code, SessionErrorCode::CredentialsNotFound);
}

#[test]
fn should_refresh_heuristic() {
    let m = manager();
    m.authenticate("a".into(), "r".into(), None, 3_600_000, 3_600_000).unwrap();
    assert!(m.should_refresh().is_ok());
}

#[test]
fn credentials_expiry_helpers() {
    let c = creds();
    assert!(!c.access_token_expired());
    assert!(!c.refresh_token_expired());
    assert!(c.access_token_ttl_ms() > 3_000_000);
    assert!(!c.should_refresh(50));
}

#[test]
fn credentials_should_refresh_when_near_expiry() {
    let c = creds();
    let lifetime = c.access_token_expires_at_ms.saturating_sub(c.issued_at_ms);
    let threshold = 95;
    let threshold_ms = lifetime.saturating_mul(u64::from(threshold)) / 100;
    let remaining = c.access_token_ttl_ms();
    assert_eq!(c.should_refresh(threshold), remaining <= threshold_ms);
}

#[test]
fn debug_safe_view_redacts_tokens() {
    let c = creds();
    let safe = c.debug_safe();
    assert_eq!(safe.game_id, "game-1");
    assert_eq!(format!("{}", safe.access_token), "[REDACTED]");
    let dbg = format!("{c:?}");
    assert!(!dbg.contains("super-secret"));
}

#[test]
fn redact_token_masks_middle() {
    let redacted = redact_token("abcdefghij");
    assert!(redacted.starts_with("abcd"));
    assert!(redacted.ends_with("[REDACTED]"));
    assert_eq!(redact_token("ab"), "[REDACTED]");
    assert_eq!(redact_token(""), "");
}

#[test]
fn redacted_token_display_never_leaks() {
    let rt = RedactedToken::new("super-secret-value");
    assert!(!rt.is_empty());
    let disp = format!("{rt:?}");
    assert!(!disp.contains("super-secret-value"));
}

#[test]
fn sensitive_field_classification() {
    assert!(is_sensitive_field("access_token"));
    assert!(is_sensitive_field("refresh_token"));
    assert!(!is_sensitive_field("game_id"));
    assert!(!is_sensitive_field("message_id"));
}

#[test]
fn store_ephemeral_fresh_each_time() {
    let store = EphemeralCredentialStore::new();
    let m = SessionManager::new(Arc::new(store), "g".into(), 50);
    m.authenticate("a".into(), "r".into(), None, 60_000, 60_000).unwrap();
    assert!(m.credentials().unwrap().is_some());
    assert!(m.credentials().unwrap().is_some());
}

#[test]
fn error_code_str_unique() {
    let codes = [
        SessionErrorCode::AuthenticationFailed,
        SessionErrorCode::TokenExpired,
        SessionErrorCode::RefreshFailed,
        SessionErrorCode::RefreshInProgress,
        SessionErrorCode::CredentialsNotFound,
        SessionErrorCode::RefreshFailedTransient,
        SessionErrorCode::SessionRevoked,
        SessionErrorCode::CredentialStoreFailed,
        SessionErrorCode::InvalidCredentialFormat,
        SessionErrorCode::ConcurrentAuthentication,
        SessionErrorCode::LogoutFailed,
        SessionErrorCode::ScopeMismatch,
    ];
    let set: std::collections::HashSet<_> = codes.iter().map(SessionErrorCode::code_str).collect();
    assert_eq!(set.len(), codes.len());
}

#[test]
fn session_error_code_str() {
    assert_eq!(SessionErrorCode::CredentialsNotFound.code_str(), "MBX-SESSION-005");
    assert_eq!(SessionErrorCode::RefreshFailed.code_str(), "MBX-SESSION-003");
}
