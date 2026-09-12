//! MusterBox SDK Bevy adapter.
//!
//! A thin, stateless ECS relay between a Bevy application and the certified
//! MusterBox Rust SDK (ADR-091). All business logic — authentication, session
//! management, networking, transport, protocol parsing, purchases, retries and
//! event processing — lives in the `musterbox-sdk` core. This crate only
//! bridges the core's engine-safe surface onto Bevy resources, systems, events
//! and scheduling.
//!
//! ```no_run
//! use musterbox_bevy::prelude::*;
//! use musterbox_config::ValidationMode;
//!
//! let raw = MusterBoxConfig::from_json_str(
//!     r#"{"game":{"game_id":"my-game","display_name":"My Game","environment":"sandbox"}}"#,
//! )
//! .expect("valid config json");
//! let unvalidated = UnvalidatedConfig::new(raw);
//!
//! bevy_app::App::new()
//!     .add_plugins(MusterBoxPlugin::new(unvalidated, ValidationMode::Standard).expect("valid configuration"))
//!     .run();
//! ```

#![forbid(unsafe_code)]
#![allow(
    clippy::module_name_repetitions,
    clippy::must_use_candidate,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::uninlined_format_args,
    clippy::redundant_clone,
    clippy::significant_drop_tightening
)]

pub mod auth;
pub mod components;
pub mod config;
pub mod diagnostics;
pub mod error;
pub mod events;
pub mod plugin;
pub mod purchase;
pub mod resources;
pub mod runtime;
pub mod systems;

pub use auth::MusterBoxAuthResult;
pub use components::{MusterBoxPinSession, MusterBoxSdkAware};
pub use config::MusterBoxConfigResource;
pub use diagnostics::MusterBoxDiagnostics;
pub use error::{MusterBoxAdapterError, MusterBoxErrorCode};
pub use events::{MusterBoxCommand, MusterBoxCommandOutcome, MusterBoxEvent, MusterBoxEventKind};
pub use plugin::{MusterBoxPlugin, MusterBoxPluginOptions};
pub use purchase::{
    MusterBoxPurchaseCommand, MusterBoxPurchaseCommands, MusterBoxPurchaseEvent,
    MusterBoxPurchaseResource,
};
pub use resources::{
    MusterBoxCommands, MusterBoxSdkResource, MusterBoxSessionResource, MusterBoxState,
    MusterBoxStateValue,
};
pub use runtime::MusterBoxRuntimeStatus;

/// Common imports for Bevy integrators.
pub mod prelude {
    pub use crate::auth::MusterBoxAuthResult;
    pub use crate::components::{MusterBoxPinSession, MusterBoxSdkAware};
    pub use crate::config::MusterBoxConfigResource;
    pub use crate::diagnostics::MusterBoxDiagnostics;
    pub use crate::error::{MusterBoxAdapterError, MusterBoxErrorCode};
    pub use crate::events::{
        MusterBoxCommand, MusterBoxCommandOutcome, MusterBoxEvent, MusterBoxEventKind,
    };
    pub use crate::plugin::{MusterBoxPlugin, MusterBoxPluginOptions};
    pub use crate::purchase::{
        MusterBoxPurchaseCommand, MusterBoxPurchaseCommands, MusterBoxPurchaseEvent,
        MusterBoxPurchaseResource,
    };
    pub use crate::resources::{
        MusterBoxCommands, MusterBoxSdkResource, MusterBoxSessionResource, MusterBoxState,
        MusterBoxStateValue,
    };
    pub use crate::runtime::MusterBoxRuntimeStatus;
    pub use musterbox_config::{
        Environment, GameConfig, MusterBoxConfig, UnvalidatedConfig, ValidatedConfig,
        ValidationMode,
    };
    pub use musterbox_sdk::{
        MintRequest, PinSession, PinVerifyOutcome, PurchasePreflight, VerifyRequest,
    };
}
