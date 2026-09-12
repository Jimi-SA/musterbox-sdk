//! Browser storage adapters.
//!
//! The credential store is the only storage a browser runtime needs by
//! default: it persists session credentials through the shared
//! [`musterbox_session::CredentialStore`] contract. Which browser backing to
//! use is decided at `init` time (memory / localStorage / sessionStorage).

use std::sync::Arc;

use musterbox_session::{CredentialStore, SessionCredentials, SessionError, SessionErrorCode};

use crate::platform::KvStorage;

/// The key under which credentials are stored in the browser store.
const CREDENTIALS_KEY: &str = "musterbox.credentials.v1";

/// A [`CredentialStore`] backed by any [`KvStorage`] implementation.
///
/// Credentials are serialized as JSON and stored under a single versioned
/// key so a schema change invalidates old entries rather than corrupting them.
pub struct KvCredentialStore {
    kv: Arc<dyn KvStorage>,
    key: String,
}

impl KvCredentialStore {
    /// Create a store over the given key/value backend.
    #[must_use]
    pub fn new(kv: Arc<dyn KvStorage>) -> Self {
        Self {
            kv,
            key: CREDENTIALS_KEY.to_string(),
        }
    }

    fn decode(&self, raw: &str) -> Result<SessionCredentials, SessionError> {
        serde_json::from_str(raw).map_err(|e| {
            SessionError::new(
                SessionErrorCode::InvalidCredentialFormat,
                format!("stored credentials are not valid: {e}"),
            )
        })
    }
}

impl CredentialStore for KvCredentialStore {
    fn store(&self, credentials: &SessionCredentials) -> Result<(), SessionError> {
        let raw = serde_json::to_string(credentials).map_err(|e| {
            SessionError::new(
                SessionErrorCode::CredentialStoreFailed,
                format!("failed to serialize credentials: {e}"),
            )
        })?;
        self.kv.set(&self.key, &raw);
        Ok(())
    }

    fn load(&self) -> Result<Option<SessionCredentials>, SessionError> {
        match self.kv.get(&self.key) {
            Some(raw) => self.decode(&raw).map(Some),
            None => Ok(None),
        }
    }

    fn clear(&self) -> Result<(), SessionError> {
        self.kv.remove(&self.key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::MemoryKvStorage;
    use uuid::Uuid;

    fn sample_creds() -> SessionCredentials {
        SessionCredentials {
            access_token: "access-token".into(),
            refresh_token: "refresh-token".into(),
            resume_token: Some("resume-token".into()),
            game_id: "game-1".into(),
            session_id: Uuid::new_v4(),
            issued_at_ms: 1_000,
            access_token_expires_at_ms: 301_000,
            refresh_token_expires_at_ms: 3_601_000,
        }
    }

    #[test]
    fn store_and_load_roundtrip() {
        let store = KvCredentialStore::new(Arc::new(MemoryKvStorage::new()));
        let creds = sample_creds();
        store.store(&creds).unwrap();
        let loaded = store.load().unwrap().expect("stored");
        assert_eq!(loaded.access_token, "access-token");
        assert_eq!(loaded.session_id, creds.session_id);
    }

    #[test]
    fn load_empty_returns_none() {
        let store = KvCredentialStore::new(Arc::new(MemoryKvStorage::new()));
        assert!(store.load().unwrap().is_none());
    }

    #[test]
    fn clear_removes_credentials() {
        let store = KvCredentialStore::new(Arc::new(MemoryKvStorage::new()));
        store.store(&sample_creds()).unwrap();
        store.clear().unwrap();
        assert!(store.load().unwrap().is_none());
    }

    #[test]
    fn corrupt_entry_is_rejected() {
        let kv = MemoryKvStorage::new();
        kv.set(CREDENTIALS_KEY, "{not json");
        let store = KvCredentialStore::new(Arc::new(kv));
        let result = store.load();
        assert_eq!(
            result.unwrap_err().code,
            SessionErrorCode::InvalidCredentialFormat
        );
    }
}
