//! The Bevy plugin entry point.

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;

use musterbox_config::{UnvalidatedConfig, ValidatedConfig, ValidationMode};
use musterbox_runtime::TickBudget;
use musterbox_sdk::ShutdownMode;

use crate::config::{MusterBoxConfigResource, validate_config};
use crate::diagnostics::MusterBoxDiagnostics;
use crate::error::MusterBoxAdapterError;
use crate::events::{MusterBoxCommandOutcome, MusterBoxEvent};
use crate::purchase::{
    MusterBoxPurchaseCommands, MusterBoxPurchaseEvent, MusterBoxPurchaseResource,
};
use crate::resources::{
    MusterBoxCommands, MusterBoxSdkResource, MusterBoxSessionResource, MusterBoxState,
};
use crate::runtime::MusterBoxRuntimeStatus;

/// Plugin options.
///
/// Defaults match the certified runtime: `max_events_per_frame = 128`,
/// `tick_budget = TickBudget::default()`, `shutdown_mode = Graceful`.
#[derive(Resource, Debug, Clone)]
pub struct MusterBoxPluginOptions {
    /// Maximum SDK events drained per frame (bounded, non-blocking).
    pub max_events_per_frame: usize,
    /// Per-frame manual-mode tick budget (core-owned processing limits).
    pub tick_budget: TickBudget,
    /// Shutdown mode used on app exit.
    pub shutdown_mode: ShutdownMode,
}

impl Default for MusterBoxPluginOptions {
    fn default() -> Self {
        Self {
            max_events_per_frame: 128,
            tick_budget: TickBudget::default(),
            shutdown_mode: ShutdownMode::Graceful,
        }
    }
}

/// The MusterBox Bevy plugin (ADR-091).
///
/// Validates the caller's configuration via the certified
/// `musterbox-config` crate, then inserts resources and systems that relay the
/// core's engine-safe surface onto Bevy:
///
/// * **Startup** — [`crate::systems::musterbox_startup`] initializes and starts
///   the SDK and populates the purchase client.
/// * **Update** — [`crate::systems::musterbox_dispatch_commands`],
///   [`crate::systems::musterbox_purchase_dispatch`],
///   [`crate::systems::musterbox_poll_events`] and
///   [`crate::systems::musterbox_mirror_state`] drain commands (including
///   purchases), forward SDK events, and mirror session, runtime and
///   diagnostics state each frame.
/// * **Last** — [`crate::systems::musterbox_shutdown`] shuts the SDK down
///   gracefully when the app exits.
///
/// # Example
///
/// ```no_run
/// use musterbox_bevy::prelude::*;
/// use musterbox_config::ValidationMode;
///
/// let raw = MusterBoxConfig::from_json_str(
///     r#"{"game":{"game_id":"my-game","display_name":"My Game","environment":"sandbox"}}"#,
/// )
/// .expect("valid config json");
/// let plugin = MusterBoxPlugin::new(UnvalidatedConfig::new(raw), ValidationMode::Standard)
///     .expect("valid configuration");
/// bevy_app::App::new().add_plugins(plugin).run();
/// ```
#[derive(Debug, Clone)]
pub struct MusterBoxPlugin {
    config: ValidatedConfig,
    options: MusterBoxPluginOptions,
}

impl MusterBoxPlugin {
    /// Create the plugin from an unvalidated configuration. Validation is
    /// delegated to the certified `musterbox-config` crate.
    ///
    /// # Errors
    ///
    /// Returns [`MusterBoxAdapterError::InvalidConfig`] when the configuration
    /// fails validation.
    pub fn new(
        config: UnvalidatedConfig,
        mode: ValidationMode,
    ) -> Result<Self, MusterBoxAdapterError> {
        Ok(Self {
            config: validate_config(config, mode)?,
            options: MusterBoxPluginOptions::default(),
        })
    }

    /// Create the plugin from an already-validated configuration (no
    /// re-validation).
    #[must_use]
    pub fn from_validated(config: ValidatedConfig) -> Self {
        Self {
            config,
            options: MusterBoxPluginOptions::default(),
        }
    }

    /// Override plugin options (per-frame event cap, tick budget, shutdown
    /// mode).
    #[must_use]
    pub fn with_options(mut self, options: MusterBoxPluginOptions) -> Self {
        self.options = options;
        self
    }
}

impl Plugin for MusterBoxPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(MusterBoxSdkResource::default());
        app.insert_resource(MusterBoxState::default());
        app.insert_resource(MusterBoxSessionResource::default());
        app.insert_resource(MusterBoxCommands::default());
        app.insert_resource(MusterBoxConfigResource(self.config.clone()));
        app.insert_resource(self.options.clone());
        app.insert_resource(MusterBoxPurchaseResource::default());
        app.insert_resource(MusterBoxPurchaseCommands::default());
        app.insert_resource(MusterBoxRuntimeStatus::default());
        app.insert_resource(MusterBoxDiagnostics::default());

        app.add_message::<MusterBoxEvent>();
        app.add_message::<MusterBoxCommandOutcome>();
        app.add_message::<crate::auth::MusterBoxAuthResult>();
        app.add_message::<MusterBoxPurchaseEvent>();

        app.add_systems(Startup, crate::systems::musterbox_startup);
        app.add_systems(
            Update,
            (
                crate::systems::musterbox_dispatch_commands,
                crate::purchase::musterbox_purchase_dispatch,
                crate::systems::musterbox_poll_events,
                crate::systems::musterbox_mirror_state,
            ),
        );
        app.add_systems(
            Last,
            crate::systems::musterbox_shutdown
                .run_if(|sdk: Res<MusterBoxSdkResource>| sdk.sdk().is_some()),
        );
    }
}
