//! # musterbox-runtime
//!
//! The runtime crate of the `MusterBox` cross-engine SDK.
//!
//! ## Responsibility
//!
//! This crate provides:
//!
//! - SDK lifecycle management
//! - Supervised background task execution
//! - Cooperative cancellation
//! - Engine-safe command submission and event delivery
//! - Bounded queues with explicit backpressure
//! - Deterministic shutdown
//! - Panic containment
//! - Runtime health and diagnostics
//! - Manual and threaded runtime modes
//!
//! ## Safety boundary
//!
//! Rust workers **never** invoke Unity, Godot, C#, GDScript, or arbitrary host
//! callbacks. The only supported engine delivery method is polling.
//!
//! ## No networking
//!
//! This crate contains zero networking code. Transport, HTTP, and WebSocket
//! implementations belong in future crates.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::pedantic,
    clippy::nursery,
    clippy::module_name_repetitions,
    clippy::must_use_candidate,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::missing_const_for_fn,
    clippy::doc_markdown,
    clippy::unused_async,
    clippy::significant_drop_in_scrutinee,
    clippy::wildcard_imports,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::too_many_lines,
    clippy::if_not_else,
    clippy::module_inception,
    clippy::return_self_not_must_use,
    clippy::similar_names,
    clippy::must_use_unit,
    clippy::fn_params_excessive_bools,
    clippy::items_after_statements,
    clippy::redundant_else,
    clippy::semicolon_if_nothing_returned,
    clippy::match_wildcard_for_single_variants,
    clippy::default_trait_access,
    clippy::ignored_unit_patterns,
    clippy::ref_option_ref,
    clippy::field_reassign_with_default,
    clippy::struct_field_names,
    clippy::needless_pass_by_value,
    clippy::unnecessary_wraps,
    clippy::use_self,
    clippy::uninlined_format_args,
    clippy::manual_string_new,
    clippy::useless_vec,
    unused_imports,
    unused_variables,
    dead_code
)]

pub mod cancel;
pub mod clock;
pub mod command_queue;
pub mod config;
pub mod error;
pub mod event_queue;
pub mod health;
pub mod lifecycle;
pub mod runtime;
pub mod timer;
pub mod worker;

// Re-exports for convenience
pub use cancel::CancellationToken;
pub use clock::{Clock, ManualClock, SystemClock};
pub use command_queue::{CommandQueue, SubmitResult};
pub use config::{RuntimeMode, RuntimeOptions};
pub use error::{RuntimeError, RuntimeErrorCode};
pub use event_queue::{DeliveryClass, EventQueue, QueuedEvent};
pub use health::{DiagnosticsSnapshot, HealthStatus, RuntimeHealth};
pub use lifecycle::RuntimeState;
pub use runtime::{RuntimeController, RuntimeHandle, SdkRuntime, TickBudget, TickResult};
pub use timer::{TimerId, TimerScheduler};
pub use worker::{RestartPolicy, Worker, WorkerClass};

/// Current SDK version constant.
pub const SDK_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Current protocol version.
pub const PROTOCOL_VERSION: &str = "1.0";
