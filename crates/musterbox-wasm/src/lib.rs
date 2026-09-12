//! # musterbox-wasm
//!
//! The MusterBox SDK WebAssembly platform runtime.
//!
//! This crate is the browser counterpart of the native SDK. It wires the
//! platform-neutral building blocks (manual-mode runtime, session manager,
//! shared auth contract, config manifest) to browser services (`fetch`,
//! `WebSocket`, localStorage/sessionStorage, `Date.now()`) and exposes a
//! plain-function JavaScript API.
//!
//! ## Platform model
//!
//! - **`wasm32-unknown-unknown`** is the single browser target. The
//!   [`crate::api`] module (wasm-bindgen exports) and the browser transports
//!   ([`crate::transport::http`], [`crate::transport::ws`]) are gated to it.
//! - **Host builds** (used for unit tests) compile the platform-neutral core
//!   — [`crate::config`], [`crate::error`], [`crate::platform`],
//!   [`crate::storage`], [`crate::auth`], [`crate::runtime`] — against
//!   deterministic test doubles in [`crate::transport::test`].
//!
//! ## No engine adapters
//!
//! Like every crate in the workspace, this crate does **not** implement any
//! engine-specific delivery. Events are drained by the host via
//! `tick()` + `pollEvents()`.
//!
//! ## Getting started
//!
//! ```no_run
//! # // The JS boundary is wasm32-only; the crate core is documented here.
//! ```

#![allow(
    clippy::module_name_repetitions,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::doc_markdown,
    clippy::uninlined_format_args,
    clippy::wildcard_imports,
    clippy::pedantic,
    clippy::nursery,
    clippy::too_many_lines,
    clippy::redundant_closure,
    clippy::ref_option_ref,
    clippy::unwrap_used,
    clippy::expect_used,
    // The runtime is deliberately single-threaded: `WasmRuntime` holds
    // non-`Send` platform trait objects (browser `Closure`s and futures), so
    // wrapping them in `Arc` is intentional.
    clippy::arc_with_non_send_sync
)]

pub mod config;
pub mod error;
pub mod platform;
pub mod runtime;
pub mod storage;

pub mod auth;
pub mod transport;

#[cfg(target_arch = "wasm32")]
pub mod api;
#[cfg(target_arch = "wasm32")]
pub mod browser;

pub use config::WasmConfig;
pub use error::{WasmError, WasmErrorCode};
pub use runtime::WasmRuntime;
