#![allow(
    unsafe_code,
    dead_code,
    clippy::module_name_repetitions,
    clippy::must_use_candidate,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::too_many_arguments
)]

extern crate gdext as godot;

mod config;
mod editor_plugin;
mod error;
mod event;
mod sdk;
mod secure_modal;
mod session;
mod signals;

use gdext::prelude::*;

struct MusterBoxGodotExtension;

#[gdextension]
unsafe impl ExtensionLibrary for MusterBoxGodotExtension {}
