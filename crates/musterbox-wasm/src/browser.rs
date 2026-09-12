//! Browser platform services (`wasm32-unknown-unknown` only).
//!
//! Provides the real implementations of [`KvStorage`] (localStorage /
//! sessionStorage) and [`Clock`] (`Date.now()`) used by the runtime in the
//! browser.

use std::sync::Arc;

use web_sys::Storage;

use crate::platform::{Clock, KvStorage};

/// A key/value store backed by a browser `Storage` object.
#[derive(Debug, Clone)]
pub struct WebKvStorage(Storage);

impl WebKvStorage {
    fn new(storage: Storage) -> Self {
        Self(storage)
    }

    /// Access the browser `localStorage`.
    ///
    /// # Errors
    ///
    /// Returns an error when no window or storage is available (e.g. storage
    /// disabled or in a non-browser context).
    pub fn local() -> Result<Arc<dyn KvStorage>, String> {
        let window = web_sys::window().ok_or_else(|| "no window available".to_string())?;
        let storage = window
            .local_storage()
            .map_err(|_| "localStorage access failed".to_string())?
            .ok_or_else(|| "localStorage is unavailable".to_string())?;
        Ok(Arc::new(WebKvStorage::new(storage)))
    }

    /// Access the browser `sessionStorage`.
    ///
    /// # Errors
    ///
    /// Returns an error when no window or storage is available.
    pub fn session() -> Result<Arc<dyn KvStorage>, String> {
        let window = web_sys::window().ok_or_else(|| "no window available".to_string())?;
        let storage = window
            .session_storage()
            .map_err(|_| "sessionStorage access failed".to_string())?
            .ok_or_else(|| "sessionStorage is unavailable".to_string())?;
        Ok(Arc::new(WebKvStorage::new(storage)))
    }
}

impl KvStorage for WebKvStorage {
    fn get(&self, key: &str) -> Option<String> {
        self.0.get_item(key).ok().flatten()
    }

    fn set(&self, key: &str, value: &str) {
        let _ = self.0.set_item(key, value);
    }

    fn remove(&self, key: &str) {
        let _ = self.0.remove_item(key);
    }
}

/// Wall clock backed by the browser `Date.now()` (unix milliseconds).
#[derive(Debug, Default)]
pub struct BrowserClock;

impl Clock for BrowserClock {
    fn now_ms(&self) -> u64 {
        js_sys::Date::now() as u64
    }
}
