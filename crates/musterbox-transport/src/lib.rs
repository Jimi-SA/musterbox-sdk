#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::exit,)
)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_const_for_fn,
    clippy::must_use_candidate,
    clippy::uninlined_format_args,
    clippy::use_self,
    clippy::redundant_closure_for_method_calls,
    clippy::too_many_lines,
    clippy::wildcard_imports,
    clippy::doc_markdown,
    clippy::match_same_arms,
    clippy::option_if_let_else,
    clippy::bool_to_int_with_if,
    clippy::derivable_impls,
    clippy::if_not_else,
    clippy::explicit_iter_loop,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::approx_constant,
    clippy::cast_sign_loss,
    clippy::module_name_repetitions,
    clippy::similar_names,
    clippy::struct_excessive_bools,
    clippy::too_many_arguments,
    clippy::needless_pass_by_value,
    clippy::return_self_not_must_use,
    clippy::trivially_copy_pass_by_ref,
    clippy::or_fun_call,
    clippy::future_not_send,
    clippy::missing_panics_doc,
    clippy::inherent_to_string_shadow_display,
    clippy::if_same_then_else
)]

pub mod client;
pub mod correlation;
pub mod endpoint;
pub mod error;
pub mod idempotency;
pub mod message;
pub mod redact;
pub mod retry;

pub use client::ControlPlaneClient;
pub use correlation::CorrelationId;
pub use endpoint::{DefaultEndpointResolver, EndpointResolver};
pub use error::{Retryability, TransportError, TransportErrorCode};
pub use idempotency::{IdempotencyKey, IdempotencyTracker};
pub use message::{ParsedProtocolMessage, ValidatedProtocolMessage, ValidationError};
pub use retry::{RetryDecision, RetryPolicy, RetryState};
