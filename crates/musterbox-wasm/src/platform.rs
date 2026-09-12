//! Platform boundary for the WebAssembly runtime.
//!
//! Everything browser-specific (fetch, WebSocket, localStorage, timers,
//! performance clocks) is expressed as a small set of traits. The runtime core
//! depends only on these traits, so it stays host-testable and each trait gets
//! a real browser implementation (in the wasm32-gated modules) and a
//! deterministic in-memory test double (used by `#[cfg(test)]`).

use std::future::Future;
use std::pin::Pin;

/// An outgoing HTTP request.
#[derive(Debug, Clone)]
pub struct HttpRequest {
    /// Fully resolved URL.
    pub url: String,
    /// Extra headers applied on top of the SDK defaults.
    pub headers: Vec<(String, String)>,
    /// Serialized JSON body.
    pub body: serde_json::Value,
    /// Per-request timeout in milliseconds.
    pub timeout_ms: u64,
}

/// An HTTP response.
#[derive(Debug, Clone)]
pub struct HttpResponse {
    /// HTTP status code.
    pub status: u16,
    /// Response body as raw bytes.
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// Parse the response body as JSON, tolerating empty bodies.
    ///
    /// # Errors
    ///
    /// Returns a descriptive error when the body is not valid JSON.
    pub fn json(&self) -> Result<serde_json::Value, String> {
        if self.body.is_empty() {
            return Ok(serde_json::Value::Null);
        }
        serde_json::from_slice(&self.body).map_err(|e| format!("response is not valid JSON: {e}"))
    }

    /// Interpret an HTTP status code as a protocol-level outcome.
    #[must_use]
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// A platform HTTP transport (fetch on the browser).
///
/// Futures are deliberately **not** `Send` so the same trait serves the
/// single-threaded wasm executor and host test doubles.
pub trait HttpTransport: Sync {
    /// Perform a single JSON POST request.
    fn post_json<'a>(
        &'a self,
        request: &'a HttpRequest,
    ) -> Pin<Box<dyn Future<Output = Result<HttpResponse, String>> + 'a>>;
}

/// A browser-style key/value storage (localStorage / sessionStorage / memory).
pub trait KvStorage: Send + Sync {
    /// Read a value, or `None` when absent.
    fn get(&self, key: &str) -> Option<String>;
    /// Write a value.
    fn set(&self, key: &str, value: &str);
    /// Remove a value.
    fn remove(&self, key: &str);
}

/// A monotonic-ish wall clock in unix milliseconds.
pub trait Clock: Send + Sync {
    /// Current time in milliseconds since the UNIX epoch.
    fn now_ms(&self) -> u64;
}

/// Wall clock backed by `std::time::SystemTime`.
///
/// Used by host tests and the native side of the runtime. The browser uses a
/// `Date.now()`-backed clock instead (see the wasm32 modules) because std
/// `SystemTime` on `wasm32-unknown-unknown` is boot-relative.
#[derive(Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
}

/// A WebSocket transport for real-time event streaming.
///
/// The API is connection-oriented and poll-driven so it maps cleanly onto the
/// browser's event-loop model and the SDK's manual tick model. Not `Send` or
/// `Sync`: the browser implementation holds `wasm_bindgen::Closure`s, which are
/// deliberately single-threaded, and the runtime is confined to one thread.
pub trait WebSocketTransport {
    /// Open a connection to `url` with the given auth headers.
    ///
    /// # Errors
    ///
    /// Returns an error when the URL is invalid or the socket is already open.
    fn connect(&self, url: &str, headers: &[(&str, &str)]) -> Result<(), String>;
    /// Send a text frame.
    ///
    /// # Errors
    ///
    /// Returns an error when the socket is not open.
    fn send_text(&self, data: &str) -> Result<(), String>;
    /// Poll the next buffered text message, if any.
    fn poll_message(&self) -> Option<String>;
    /// Whether the socket is currently open.
    fn is_open(&self) -> bool;
    /// The last close reason, if the socket closed unexpectedly.
    fn close_reason(&self) -> Option<String>;
    /// Close the socket.
    ///
    /// # Errors
    ///
    /// Returns an error when the socket is not open.
    fn close(&self) -> Result<(), String>;
}

/// In-memory key/value storage, used as a host test double and the
/// `memory` credential-store backend in the browser.
#[derive(Debug, Default)]
pub struct MemoryKvStorage {
    inner: std::sync::Mutex<std::collections::HashMap<String, String>>,
}

impl MemoryKvStorage {
    /// Create an empty in-memory store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl KvStorage for MemoryKvStorage {
    fn get(&self, key: &str) -> Option<String> {
        self.inner.lock().ok().and_then(|m| m.get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) {
        if let Ok(mut m) = self.inner.lock() {
            m.insert(key.to_string(), value.to_string());
        }
    }

    fn remove(&self, key: &str) {
        if let Ok(mut m) = self.inner.lock() {
            m.remove(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_kv_roundtrip() {
        let store = MemoryKvStorage::new();
        assert!(store.get("k").is_none());
        store.set("k", "v");
        assert_eq!(store.get("k").as_deref(), Some("v"));
        store.remove("k");
        assert!(store.get("k").is_none());
    }

    #[test]
    fn system_clock_reports_epoch_time() {
        let clock = SystemClock;
        assert!(clock.now_ms() > 1_600_000_000_000);
    }

    #[test]
    fn http_response_parses_json() {
        let response = HttpResponse {
            status: 200,
            body: br#"{"ok":true}"#.to_vec(),
        };
        let json = response.json().unwrap();
        assert_eq!(json["ok"], true);
        assert!(response.is_success());
    }

    #[test]
    fn http_response_empty_body_is_null() {
        let response = HttpResponse {
            status: 204,
            body: Vec::new(),
        };
        assert_eq!(response.json().unwrap(), serde_json::Value::Null);
    }

    #[test]
    fn http_response_invalid_json_errors() {
        let response = HttpResponse {
            status: 200,
            body: b"not json".to_vec(),
        };
        assert!(response.json().is_err());
    }
}
