#![allow(
    clippy::missing_errors_doc,
    clippy::missing_const_for_fn,
    clippy::must_use_candidate,
    clippy::uninlined_format_args,
    clippy::doc_markdown,
    clippy::module_name_repetitions,
    clippy::wildcard_imports,
    clippy::future_not_send,
    clippy::missing_panics_doc,
    clippy::inherent_to_string_shadow_display,
    clippy::large_enum_variant,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::redundant_clone,
    clippy::ignored_unit_patterns,
    clippy::significant_drop_tightening,
    clippy::match_same_arms,
    clippy::derive_partial_eq_without_eq,
    clippy::unnested_or_patterns,
    clippy::map_unwrap_or,
    clippy::return_self_not_must_use,
    clippy::use_self,
    clippy::equatable_if_let
)]

pub mod error;
pub mod heartbeat;
pub mod resume;
pub mod sequence;
pub mod state_machine;
pub mod websocket;

pub use error::{WsError, WsErrorCode};
pub use heartbeat::HeartbeatMonitor;
pub use resume::{ResumeState, ResumeToken};
pub use sequence::SequenceTracker;
pub use state_machine::{ConnectionState, StateMachine};
pub use websocket::{EventPlane, SessionProvider};
