use std::sync::Mutex;

use crate::credentials::SessionCredentials;
use crate::error::{SessionError, SessionErrorCode};

pub trait CredentialStore: Send + Sync {
    fn store(&self, credentials: &SessionCredentials) -> Result<(), SessionError>;
    fn load(&self) -> Result<Option<SessionCredentials>, SessionError>;
    fn clear(&self) -> Result<(), SessionError>;
}

pub struct InMemoryCredentialStore {
    inner: Mutex<Option<SessionCredentials>>,
}

impl InMemoryCredentialStore {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }
}

impl Default for InMemoryCredentialStore {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialStore for InMemoryCredentialStore {
    fn store(&self, credentials: &SessionCredentials) -> Result<(), SessionError> {
        let mut guard = self.inner.lock().map_err(|e| {
            SessionError::new(
                SessionErrorCode::CredentialStoreFailed,
                format!("store lock poisoned: {e}"),
            )
        })?;
        *guard = Some(credentials.clone());
        Ok(())
    }

    fn load(&self) -> Result<Option<SessionCredentials>, SessionError> {
        let guard = self.inner.lock().map_err(|e| {
            SessionError::new(
                SessionErrorCode::CredentialStoreFailed,
                format!("store lock poisoned: {e}"),
            )
        })?;
        Ok(guard.clone())
    }

    fn clear(&self) -> Result<(), SessionError> {
        let mut guard = self.inner.lock().map_err(|e| {
            SessionError::new(
                SessionErrorCode::CredentialStoreFailed,
                format!("store lock poisoned: {e}"),
            )
        })?;
        *guard = None;
        Ok(())
    }
}

pub struct EphemeralCredentialStore {
    inner: Mutex<Option<SessionCredentials>>,
}

impl EphemeralCredentialStore {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }
}

impl Default for EphemeralCredentialStore {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialStore for EphemeralCredentialStore {
    fn store(&self, credentials: &SessionCredentials) -> Result<(), SessionError> {
        let mut guard = self.inner.lock().map_err(|e| {
            SessionError::new(
                SessionErrorCode::CredentialStoreFailed,
                format!("store lock poisoned: {e}"),
            )
        })?;
        *guard = Some(credentials.clone());
        Ok(())
    }

    fn load(&self) -> Result<Option<SessionCredentials>, SessionError> {
        let guard = self.inner.lock().map_err(|e| {
            SessionError::new(
                SessionErrorCode::CredentialStoreFailed,
                format!("store lock poisoned: {e}"),
            )
        })?;
        Ok(guard.clone())
    }

    fn clear(&self) -> Result<(), SessionError> {
        let mut guard = self.inner.lock().map_err(|e| {
            SessionError::new(
                SessionErrorCode::CredentialStoreFailed,
                format!("store lock poisoned: {e}"),
            )
        })?;
        *guard = None;
        Ok(())
    }
}

impl Drop for EphemeralCredentialStore {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.inner.lock() {
            *guard = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::SessionCredentials;

    fn sample_creds() -> SessionCredentials {
        SessionCredentials::new(
            "access-token-123".into(),
            "refresh-token-456".into(),
            Some("resume-token-789".into()),
            "game-1".into(),
            300_000,
            3_600_000,
        )
    }

    #[test]
    fn store_and_load() {
        let store = InMemoryCredentialStore::new();
        let creds = sample_creds();
        store.store(&creds).unwrap();
        let loaded = store.load().unwrap().expect("should have credentials");
        assert_eq!(loaded.access_token, "access-token-123");
    }

    #[test]
    fn clear_removes_credentials() {
        let store = InMemoryCredentialStore::new();
        let creds = sample_creds();
        store.store(&creds).unwrap();
        store.clear().unwrap();
        assert!(store.load().unwrap().is_none());
    }

    #[test]
    fn empty_store_returns_none() {
        let store = InMemoryCredentialStore::new();
        assert!(store.load().unwrap().is_none());
    }

    #[test]
    fn ephemeral_discards_on_drop() {
        let store = EphemeralCredentialStore::new();
        let creds = sample_creds();
        store.store(&creds).unwrap();
        drop(store);
    }
}
