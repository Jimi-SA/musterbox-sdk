//! JavaScript-facing API (`wasm32-unknown-unknown` only).
//!
//! Exposes the browser runtime as plain functions returning JSON strings, so
//! no TypeScript/class wrappers are required to talk to it from a web app:
//!
//! ```js
//! import init, * as mb from './musterbox_wasm.js';
//! await init();
//! mb.init(JSON.stringify({ gameId: 'game-1' }));
//! mb.start();
//! await mb.authenticate('player@example.com', 'hunter2');
//! mb.submit_event('score', JSON.stringify({ points: 10 }));
//! mb.tick();
//! const events = JSON.parse(mb.poll_events(10));
//! ```
//!
//! The exports on this raw wasm-bindgen surface are snake_case. The certified
//! `@musterbox/sdk-js` package wraps them in a camelCase class API
//! (`submitEvent`, `pollEvents`, `getStatus`, ...) over the same runtime.
//!
//! Errors are returned as JSON objects `{ "code": "...", "message": "..." }`.

use std::sync::Arc;

use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

use crate::browser::{BrowserClock, WebKvStorage};
use crate::config::{CredentialStoreKind, WasmConfig};
use crate::error::{WasmError, WasmErrorCode};
use crate::platform::MemoryKvStorage;
use crate::runtime::{WasmRuntime, clear_global_runtime, global_runtime, set_global_runtime};
use crate::transport::http::FetchHttpTransport;
use crate::transport::ws::BrowserWebSocketTransport;

fn to_js<T: serde::Serialize>(value: &T) -> JsValue {
    JsValue::from_str(&serde_json::to_string(value).unwrap_or_else(|_| "null".to_string()))
}

fn error_to_js(error: &WasmError) -> JsValue {
    JsValue::from_str(&error.to_json().to_string())
}

fn runtime() -> Result<Arc<WasmRuntime>, JsValue> {
    global_runtime().map_err(|e| error_to_js(&e))
}

/// SDK version string.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Initialize the browser runtime from a JSON config string.
///
/// Returns the initial status JSON. Fails if already initialized.
#[wasm_bindgen]
pub fn init(config_json: &str) -> Result<JsValue, JsValue> {
    console_error_panic_hook::set_once();

    let config = WasmConfig::from_json(config_json)
        .map_err(|message| error_to_js(&WasmError::new(WasmErrorCode::InvalidConfig, message)))?;

    let kv: Arc<dyn crate::platform::KvStorage> = match config.credential_store {
        CredentialStoreKind::LocalStorage => WebKvStorage::local().map_err(|message| {
            error_to_js(&WasmError::new(
                WasmErrorCode::InitializationFailed,
                message,
            ))
        })?,
        CredentialStoreKind::SessionStorage => WebKvStorage::session().map_err(|message| {
            error_to_js(&WasmError::new(
                WasmErrorCode::InitializationFailed,
                message,
            ))
        })?,
        CredentialStoreKind::Memory => Arc::new(MemoryKvStorage::new()),
    };

    let clock: Arc<dyn crate::platform::Clock> = Arc::new(BrowserClock);

    let runtime = WasmRuntime::init(
        config,
        Arc::new(FetchHttpTransport::new()),
        Arc::new(BrowserWebSocketTransport::new()),
        kv,
        clock,
    )
    .map_err(|e| error_to_js(&e))?;

    set_global_runtime(runtime).map_err(|e| error_to_js(&e))?;
    global_runtime()
        .map(|rt| to_js(&rt.get_status()))
        .map_err(|e| error_to_js(&e))
}

/// Start the runtime (commands accepted).
#[wasm_bindgen]
pub fn start() -> Result<JsValue, JsValue> {
    let rt = runtime()?;
    rt.start().map_err(|e| error_to_js(&e))?;
    Ok(to_js(&rt.get_status()))
}

/// Authenticate with username/password. Resolves to session JSON.
#[wasm_bindgen]
pub async fn authenticate(identifier: &str, password: &str) -> Result<JsValue, JsValue> {
    let rt = runtime()?;
    let session = rt
        .authenticate(identifier, password)
        .await
        .map_err(|e| error_to_js(&e))?;
    Ok(to_js(&session))
}

/// Rotate credentials using the stored refresh token.
#[wasm_bindgen]
pub async fn refresh() -> Result<JsValue, JsValue> {
    let rt = runtime()?;
    rt.refresh().await.map_err(|e| error_to_js(&e))?;
    Ok(to_js(&rt.get_status()))
}

/// Return the authenticated session's short-lived access token (JSON string).
///
/// Only available after a successful `authenticate`/`refresh`. The token is the
/// bearer identity of the page's own MusterBox session and is released to the
/// host so it can call authenticated platform endpoints. Error shape follows
/// the standard `{ code, message }` contract on failure.
#[wasm_bindgen]
pub fn get_access_token() -> Result<JsValue, JsValue> {
    let rt = runtime()?;
    match rt.get_access_token() {
        Ok(token) => Ok(JsValue::from_str(&token)),
        Err(e) => Err(error_to_js(&e)),
    }
}

/// Log out (server revocation + local cleanup).
#[wasm_bindgen]
pub async fn logout() -> Result<JsValue, JsValue> {
    let rt = runtime()?;
    rt.logout().await.map_err(|e| error_to_js(&e))?;
    Ok(to_js(&rt.get_status()))
}

/// Submit a gameplay event (validated + enqueued). Drain with `tick` +
/// `pollEvents`.
#[wasm_bindgen]
pub fn submit_event(kind: &str, payload_json: &str) -> Result<JsValue, JsValue> {
    let rt = runtime()?;
    let result = rt
        .submit_event(kind, payload_json)
        .map_err(|e| error_to_js(&e))?;
    Ok(to_js(&result))
}

/// Advance the manual-mode runtime by one tick. Returns the tick result JSON.
#[wasm_bindgen]
pub fn tick() -> Result<JsValue, JsValue> {
    let rt = runtime()?;
    let result = rt.tick().map_err(|e| error_to_js(&e))?;
    Ok(to_js(&result))
}

/// Poll up to `maximum` emitted events (JSON array).
#[wasm_bindgen]
pub fn poll_events(maximum: u32) -> Result<JsValue, JsValue> {
    let rt = runtime()?;
    Ok(to_js(&rt.poll_events(maximum as usize)))
}

/// Current status JSON.
#[wasm_bindgen]
pub fn get_status() -> Result<JsValue, JsValue> {
    let rt = runtime()?;
    Ok(to_js(&rt.get_status()))
}

/// Diagnostics JSON.
#[wasm_bindgen]
pub fn get_diagnostics() -> Result<JsValue, JsValue> {
    let rt = runtime()?;
    Ok(to_js(&rt.get_diagnostics()))
}

/// Gracefully shut down the runtime and clear its global state.
#[wasm_bindgen]
pub fn shutdown() -> Result<JsValue, JsValue> {
    let rt = runtime()?;
    rt.shutdown().map_err(|e| error_to_js(&e))?;
    clear_global_runtime();
    Ok(JsValue::NULL)
}

/// Drain any pending async work currently scheduled on the JS executor
/// (e.g. awaited HTTP promises). Mostly useful in automated smoke tests.
#[wasm_bindgen]
pub async fn flush() -> Result<(), JsValue> {
    JsFuture::from(js_sys::Promise::resolve(&JsValue::UNDEFINED))
        .await
        .map_err(|e| JsValue::from_str(&format!("flush failed: {e:?}")))?;
    Ok(())
}
