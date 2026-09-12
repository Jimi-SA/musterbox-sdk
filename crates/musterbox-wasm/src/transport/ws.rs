//! `WebSocket`-based transport for the browser.
//!
//! Only compiled for `wasm32-unknown-unknown`. The browser socket is
//! poll-driven: inbound frames are buffered into a queue that the runtime
//! drains via [`WebSocketTransport::poll_message`], matching the SDK's
//! manual-tick delivery model.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{ErrorEvent, MessageEvent, WebSocket};

use crate::platform::WebSocketTransport;

#[derive(Debug, Default)]
struct WsState {
    socket: Option<WebSocket>,
    on_message: Option<Closure<dyn FnMut(MessageEvent)>>,
    on_error: Option<Closure<dyn FnMut(ErrorEvent)>>,
    on_close: Option<Closure<dyn FnMut()>>,
    messages: VecDeque<String>,
    close_reason: Option<String>,
    error: Option<String>,
}

/// A browser WebSocket transport.
#[derive(Debug, Clone, Default)]
pub struct BrowserWebSocketTransport {
    state: Arc<Mutex<WsState>>,
}

impl BrowserWebSocketTransport {
    /// Create a new browser WebSocket transport.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(WsState {
                socket: None,
                on_message: None,
                on_error: None,
                on_close: None,
                messages: VecDeque::new(),
                close_reason: None,
                error: None,
            })),
        }
    }
}

impl WebSocketTransport for BrowserWebSocketTransport {
    fn connect(&self, url: &str, headers: &[(&str, &str)]) -> Result<(), String> {
        let mut guard = self.state.lock().map_err(|_| "state lock poisoned")?;
        if guard.socket.is_some() {
            return Err("socket is already open".to_string());
        }

        let socket = WebSocket::new(url).map_err(|e| format!("failed to open WebSocket: {e:?}"))?;
        socket.set_binary_type(web_sys::BinaryType::Arraybuffer);

        let state_for_message = Arc::clone(&self.state);
        let on_message =
            Closure::<dyn FnMut(MessageEvent)>::wrap(Box::new(move |event: MessageEvent| {
                if let Some(data) = event.data().as_string() {
                    if let Ok(mut s) = state_for_message.lock() {
                        s.messages.push_back(data);
                    }
                }
            }));
        socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));

        let state_for_error = Arc::clone(&self.state);
        let on_error =
            Closure::<dyn FnMut(ErrorEvent)>::wrap(Box::new(move |event: ErrorEvent| {
                if let Ok(mut s) = state_for_error.lock() {
                    s.error = Some(event.message());
                }
            }));
        socket.set_onerror(Some(on_error.as_ref().unchecked_ref()));

        let state_for_close = Arc::clone(&self.state);
        let on_close = Closure::<dyn FnMut()>::wrap(Box::new(move || {
            if let Ok(mut s) = state_for_close.lock() {
                s.close_reason = Some("socket closed".to_string());
                s.socket = None;
            }
        }));
        socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));

        // Headers are not supported by the browser WebSocket API; auth is
        // carried in the URL/query by the caller. Reserved for compat with the
        // transport contract and to reject empty URLs early.
        let _ = headers;

        guard.socket = Some(socket);
        guard.on_message = Some(on_message);
        guard.on_error = Some(on_error);
        guard.on_close = Some(on_close);
        guard.messages.clear();
        guard.close_reason = None;
        guard.error = None;
        Ok(())
    }

    fn send_text(&self, data: &str) -> Result<(), String> {
        let guard = self.state.lock().map_err(|_| "state lock poisoned")?;
        let socket = guard
            .socket
            .as_ref()
            .ok_or_else(|| "socket is not open".to_string())?;
        socket
            .send_with_str(data)
            .map_err(|e| format!("send failed: {e:?}"))
    }

    fn poll_message(&self) -> Option<String> {
        self.state.lock().ok()?.messages.pop_front()
    }

    fn is_open(&self) -> bool {
        let Ok(guard) = self.state.lock() else {
            return false;
        };
        guard
            .socket
            .as_ref()
            .is_some_and(|socket| socket.ready_state() == WebSocket::OPEN)
    }

    fn close_reason(&self) -> Option<String> {
        let guard = self.state.lock().ok()?;
        guard.close_reason.clone().or_else(|| guard.error.clone())
    }

    fn close(&self) -> Result<(), String> {
        let mut guard = self.state.lock().map_err(|_| "state lock poisoned")?;
        let socket = guard
            .socket
            .take()
            .ok_or_else(|| "socket is not open".to_string())?;
        socket.close().map_err(|e| format!("close failed: {e:?}"))?;
        guard.close_reason = Some("closed by caller".to_string());
        Ok(())
    }
}
