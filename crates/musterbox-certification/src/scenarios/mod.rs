//! Certification scenario modules.
//!
//! Each module implements the scenarios for one certification category.
//! Every scenario is deterministic: it exercises real SDK, testkit and
//! protocol code paths without contacting any external service.

pub mod config;
pub mod events;
pub mod installation;
pub mod lifecycle;
pub mod network;
pub mod platform;
pub mod protocol;
pub mod security;
pub mod session;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use musterbox_config::{UnvalidatedConfig, ValidationMode};
use musterbox_sdk::{MusterBoxSdk, ValidatedConfig};
use musterbox_testkit::FixtureGenerator;

use crate::runner::CertificationResult;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Times and wraps a scenario body into a [`CertificationResult`].
#[must_use]
pub(crate) fn cert(
    test_id: &str,
    category: &str,
    scenario: &str,
    f: impl FnOnce() -> Result<String, String>,
) -> CertificationResult {
    let start = Instant::now();
    let outcome = f();
    let duration_ms = start.elapsed().as_millis() as u64;
    match outcome {
        Ok(message) => CertificationResult::from_outcome(
            test_id,
            category,
            scenario,
            duration_ms,
            true,
            message,
        ),
        Err(message) => CertificationResult::from_outcome(
            test_id,
            category,
            scenario,
            duration_ms,
            false,
            message,
        ),
    }
}

/// Builds a valid SDK configuration from the testkit fixture generator.
#[must_use]
pub(crate) fn sdk_config() -> ValidatedConfig {
    FixtureGenerator::generate_validated_config()
}

/// Initializes a fresh SDK with the standard fixture configuration.
///
/// # Panics
///
/// Panics if initialization fails (the configuration is always valid).
#[must_use]
pub(crate) fn fresh_sdk() -> MusterBoxSdk {
    MusterBoxSdk::initialize(sdk_config()).expect("fixture config must initialize")
}

/// Initializes an SDK whose command queue is limited to `capacity`.
///
/// # Panics
///
/// Panics if the derived configuration fails validation.
#[must_use]
pub(crate) fn sdk_with_queue_capacity(capacity: usize) -> MusterBoxSdk {
    let mut raw = FixtureGenerator::generate_config();
    raw.sdk.event_queue_capacity = capacity as u32;
    raw.events.batch_size = 1;
    let config = UnvalidatedConfig::new(raw)
        .validate(ValidationMode::Standard)
        .expect("capacity config must validate");
    MusterBoxSdk::initialize(config).expect("sdk must initialize")
}

/// Creates a unique temporary directory for a test.
///
/// # Panics
///
/// Panics if the directory cannot be created.
#[must_use]
pub(crate) fn temp_dir(prefix: &str) -> PathBuf {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "musterbox-cert-{prefix}-{}-{counter}",
        std::process::id()
    ));
    std::fs::create_dir_all(&path).expect("temp dir must be created");
    path
}

/// Suppresses the default panic hook while a deliberate panic is exercised.
///
/// The guard restores the previous hook when dropped, keeping intentional
/// boundary-panic scenarios quiet without affecting other diagnostics.
#[must_use]
pub(crate) fn quiet_panic_hook() -> impl Drop {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    struct Restore(Box<dyn Fn(&std::panic::PanicHookInfo) + Send + Sync>);
    impl Drop for Restore {
        fn drop(&mut self) {
            std::panic::set_hook(std::mem::replace(&mut self.0, Box::new(|_| {})));
        }
    }
    Restore(previous)
}
