//! Host-side test doubles for the platform traits.
//!
//! These are only compiled for non-wasm targets so the runtime core can be
//! exercised in ordinary `cargo test` runs. They are deterministic and
//! scriptable: tests preload canned HTTP responses and assert on recorded
//! calls.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::platform::{
    Clock, HttpRequest, HttpResponse, HttpTransport, KvStorage, WebSocketTransport,
};

/// A scriptable HTTP transport. Preload responses by full URL; recorded calls
/// are inspectable.
#[derive(Debug, Default)]
pub struct MockHttpTransport {
    responses: Mutex<HashMap<String, HttpResponse>>,
    calls: Mutex<Vec<(String, serde_json::Value)>>,
}

impl MockHttpTransport {
    /// Create an empty mock.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Record a canned response for a full URL.
    pub fn respond(&self, url: &str, response: HttpResponse) {
        self.responses
            .lock()
            .unwrap()
            .insert(url.to_string(), response);
    }

    /// The requests issued so far, in order.
    pub fn calls(&self) -> Vec<(String, serde_json::Value)> {
        self.calls.lock().unwrap().clone()
    }
}

impl HttpTransport for MockHttpTransport {
    fn post_json<'a>(
        &'a self,
        request: &'a HttpRequest,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<HttpResponse, String>> + 'a>>
    {
        Box::pin(async move {
            self.calls
                .lock()
                .unwrap()
                .push((request.url.clone(), request.body.clone()));
            self.responses
                .lock()
                .unwrap()
                .get(&request.url)
                .cloned()
                .ok_or_else(|| format!("no canned response for {}", request.url))
        })
    }
}

/// A deterministic in-memory WebSocket transport.
#[derive(Debug, Default)]
pub struct MockWebSocketTransport {
    inner: Mutex<MockWs>,
}

#[derive(Debug, Default)]
struct MockWs {
    url: Option<String>,
    sent: Vec<String>,
    incoming: std::collections::VecDeque<String>,
    open: bool,
    close_reason: Option<String>,
    connect_error: Option<String>,
}

impl MockWebSocketTransport {
    /// Create an empty mock.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Queue an inbound message to be delivered to `poll_message`.
    pub fn push_incoming(&self, message: &str) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.incoming.push_back(message.to_string());
        }
    }

    /// Fail the next `connect` attempt with the given reason.
    pub fn fail_next_connect(&self, reason: &str) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.connect_error = Some(reason.to_string());
        }
    }

    /// The frames sent through the socket, in order.
    pub fn sent(&self) -> Vec<String> {
        self.inner
            .lock()
            .map_or_else(|_| Vec::new(), |s| s.sent.clone())
    }

    /// The URL the socket last connected to.
    pub fn connected_url(&self) -> Option<String> {
        self.inner.lock().ok().and_then(|s| s.url.clone())
    }
}

impl WebSocketTransport for MockWebSocketTransport {
    fn connect(&self, url: &str, headers: &[(&str, &str)]) -> Result<(), String> {
        let _ = headers;
        let mut inner = self.inner.lock().unwrap();
        if let Some(reason) = inner.connect_error.take() {
            return Err(reason);
        }
        inner.url = Some(url.to_string());
        inner.open = true;
        inner.close_reason = None;
        inner.incoming.clear();
        Ok(())
    }

    fn send_text(&self, data: &str) -> Result<(), String> {
        let mut inner = self.inner.lock().unwrap();
        if !inner.open {
            return Err("socket is not open".to_string());
        }
        inner.sent.push(data.to_string());
        Ok(())
    }

    fn poll_message(&self) -> Option<String> {
        self.inner.lock().ok()?.incoming.pop_front()
    }

    fn is_open(&self) -> bool {
        self.inner.lock().is_ok_and(|s| s.open)
    }

    fn close_reason(&self) -> Option<String> {
        self.inner.lock().ok()?.close_reason.clone()
    }

    fn close(&self) -> Result<(), String> {
        let mut inner = self.inner.lock().unwrap();
        if !inner.open {
            return Err("socket is not open".to_string());
        }
        inner.open = false;
        inner.close_reason = Some("closed by caller".to_string());
        Ok(())
    }
}

/// A fixed-time clock for deterministic tests.
#[derive(Debug, Clone, Copy)]
pub struct FixedClock(pub u64);

impl Clock for FixedClock {
    fn now_ms(&self) -> u64 {
        self.0
    }
}

/// A key/value store wrapper over `HashMap` for tests.
#[derive(Debug, Default)]
pub struct HashMapKvStorage {
    inner: Mutex<HashMap<String, String>>,
}

impl KvStorage for HashMapKvStorage {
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
    fn mock_http_records_and_serves() {
        let http = MockHttpTransport::new();
        http.respond(
            "https://x.test/echo",
            HttpResponse {
                status: 200,
                body: br#"{"ok":true}"#.to_vec(),
            },
        );
        let response = pollster::block_on(http.post_json(&HttpRequest {
            url: "https://x.test/echo".into(),
            headers: vec![("x-test".into(), "1".into())],
            body: serde_json::json!({"a": 1}),
            timeout_ms: 5000,
        }))
        .unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.json().unwrap()["ok"], true);
        let calls = http.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "https://x.test/echo");
        assert_eq!(calls[0].1["a"], 1);
    }

    #[test]
    fn mock_http_missing_response_errors() {
        let http = MockHttpTransport::new();
        let result = pollster::block_on(http.post_json(&HttpRequest {
            url: "https://x.test/missing".into(),
            headers: vec![],
            body: serde_json::json!({}),
            timeout_ms: 5000,
        }));
        assert!(result.is_err());
    }

    #[test]
    fn mock_ws_roundtrip() {
        let ws = MockWebSocketTransport::new();
        ws.connect("wss://x.test/ws", &[]).unwrap();
        assert!(ws.is_open());
        ws.send_text("hello").unwrap();
        ws.push_incoming("world");
        assert_eq!(ws.poll_message().as_deref(), Some("world"));
        assert_eq!(ws.sent(), vec!["hello".to_string()]);
        ws.close().unwrap();
        assert!(!ws.is_open());
        assert!(ws.send_text("x").is_err());
    }

    #[test]
    fn mock_ws_connect_error() {
        let ws = MockWebSocketTransport::new();
        ws.fail_next_connect("network down");
        assert!(ws.connect("wss://x.test/ws", &[]).is_err());
    }
}
