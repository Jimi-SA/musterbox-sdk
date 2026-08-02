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
    clippy::too_many_arguments,
    clippy::ignored_unit_patterns,
    clippy::significant_drop_tightening,
    clippy::unused_async
)]

pub mod error;
pub mod pipeline;

pub use error::{PipelineError, PipelineErrorCode};
pub use pipeline::{OutboundPipeline, PipelineEvent, PipelineStatus};
