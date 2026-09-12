//! Platform transports for the WebAssembly runtime.
//!
//! The browser (`wasm32-unknown-unknown`) gets real implementations backed by
//! `fetch` ([`http::FetchHttpTransport`]) and `WebSocket`
//! ([`ws::BrowserWebSocketTransport`]). Host builds get deterministic test
//! doubles ([`test`]) so the runtime core can be unit-tested without a
//! browser.

#[cfg(target_arch = "wasm32")]
pub mod http;
#[cfg(target_arch = "wasm32")]
pub mod ws;

#[cfg(not(target_arch = "wasm32"))]
pub mod test;
