//! `fetch`-based HTTP transport for the browser.
//!
//! Only compiled for `wasm32-unknown-unknown`. Requests are issued with
//! `Content-Type: application/json`, CORS mode, and an `AbortController`
//! timeout so a slow or hung backend cannot wedge a page.

use std::future::Future;
use std::pin::Pin;

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortController, Request, RequestInit, RequestMode, Response, Window};

use crate::platform::{HttpRequest, HttpResponse, HttpTransport};

/// A browser HTTP transport built on the Fetch API.
#[derive(Debug, Clone, Default)]
pub struct FetchHttpTransport;

impl FetchHttpTransport {
    /// Create a new fetch transport.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn window(&self) -> Result<Window, String> {
        web_sys::window().ok_or_else(|| "no window available".to_string())
    }
}

impl HttpTransport for FetchHttpTransport {
    fn post_json<'a>(
        &'a self,
        request: &'a HttpRequest,
    ) -> Pin<Box<dyn Future<Output = Result<HttpResponse, String>> + 'a>> {
        Box::pin(async move {
            let window = self.window()?;

            let controller = AbortController::new()
                .map_err(|_| "failed to create AbortController".to_string())?;
            let signal = controller.signal();

            let body = JsValue::from_str(&request.body.to_string());
            let init = RequestInit::new();
            init.set_method("POST");
            init.set_mode(RequestMode::Cors);
            init.set_body(&body);
            init.set_signal(Some(&signal));

            let request_obj = Request::new_with_str_and_init(&request.url, &init)
                .map_err(|_| format!("failed to build request for {}", request.url))?;

            let headers = request_obj.headers();
            let _ = headers.set("Content-Type", "application/json");
            let _ = headers.set("Accept", "application/json");
            for (name, value) in &request.headers {
                let _ = headers.set(name, value);
            }

            // Abort the request when the timeout elapses. The closure is
            // `once` so it self-releases after firing; the abort signal is
            // what the fetch races against.
            let abort = Closure::once_into_js(move || {
                controller.abort();
            });
            window
                .set_timeout_with_callback_and_timeout_and_arguments_0(
                    abort.unchecked_ref(),
                    request.timeout_ms.min(i32::MAX as u64) as i32,
                )
                .map_err(|_| "failed to arm request timeout".to_string())?;

            let promise = window.fetch_with_request(&request_obj);
            let response: Response = JsFuture::from(promise)
                .await
                .map_err(|e| format!("request failed: {e:?}"))?
                .dyn_into()
                .map_err(|_| "response was not a Response object".to_string())?;

            let status = response.status();
            let text = response
                .text()
                .map_err(|_| "failed to read response body".to_string())?;
            let text = JsFuture::from(text)
                .await
                .map_err(|e| format!("failed to read response body: {e:?}"))?
                .as_string()
                .ok_or_else(|| "response body is not text".to_string())?;

            Ok(HttpResponse {
                status,
                body: text.into_bytes(),
            })
        })
    }
}
