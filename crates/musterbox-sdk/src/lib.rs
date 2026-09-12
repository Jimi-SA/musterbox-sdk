#![allow(
    clippy::missing_errors_doc,
    clippy::missing_const_for_fn,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::wildcard_imports,
    clippy::missing_panics_doc,
    clippy::doc_markdown,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::redundant_clone,
    clippy::ignored_unit_patterns,
    clippy::significant_drop_tightening,
    clippy::uninlined_format_args,
    clippy::large_enum_variant,
    clippy::use_self,
    clippy::redundant_closure
)]

pub mod error;
pub mod event;
pub mod handle;
pub mod purchase;
pub mod security;
pub mod status;
pub mod wallet;

pub use error::{SdkError, SdkErrorCode};
pub use event::{LifecycleEvent, PipelineEvent, SdkEvent, SessionEvent};
pub use handle::MusterBoxSdk;
pub use purchase::{
    MintRequest, PinSession, PinVerifyOutcome, PurchaseClient, PurchasePreflight, VerifyRequest,
};
pub use security::{
    EnvironmentCheckResult, EnvironmentRisk, LEVEL_SAFE, LEVEL_WARN, check_environment_integrity,
    platform,
};
pub use status::{PlayerContext, SdkLifecycleState, SdkStatus, SessionStatus, ShutdownMode};
pub use wallet::{WalletStream, WalletStreamState, WalletUpdate};

pub use musterbox_config::ValidatedConfig;
pub use musterbox_config::{MusterBoxConfig, UnvalidatedConfig, ValidationMode};
pub use musterbox_runtime::RuntimeOptions;
pub use musterbox_runtime::{RuntimeMode, TickBudget, TickResult};

pub const SDK_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ABI_VERSION_MAJOR: u32 = 1;
pub const ABI_VERSION_MINOR: u32 = 2;
pub const ABI_VERSION_PATCH: u32 = 0;

#[derive(Debug)]
pub struct EventIdRef(pub String);

impl std::fmt::Display for EventIdRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use musterbox_config::{UnvalidatedConfig, ValidationMode};
    use musterbox_runtime::TickBudget;
    use std::sync::Arc;

    fn valid_config() -> ValidatedConfig {
        use musterbox_config::Environment;
        let raw = musterbox_config::MusterBoxConfig {
            schema_version: 1,
            game: musterbox_config::GameConfig {
                game_id: "test-game".into(),
                display_name: "Test".into(),
                environment: Environment::Sandbox,
            },
            sdk: musterbox_config::SdkConfig {
                log_level: musterbox_config::LogLevel::Info,
                offline_buffering: true,
                event_queue_capacity: 256,
                shutdown_timeout_ms: 1000,
            },
            events: musterbox_config::EventConfig {
                batch_size: 10,
                flush_interval_ms: 500,
                max_event_size_bytes: 65536,
            },
            websocket: musterbox_config::WebSocketConfig {
                url_override: None,
                wallet_url_override: None,
                connect_timeout_ms: 5000,
                heartbeat_interval_ms: 30000,
                heartbeat_timeout_ms: 10000,
                max_missed_heartbeats: 3,
                reconnect_delay_ms: 1000,
                max_reconnect_attempts: 3,
                resume_lifetime_secs: 300,
            },
            session: musterbox_config::SessionConfig {
                token_refresh_threshold_percent: 80,
                credential_store_type: "in_memory".into(),
            },
            auth: musterbox_config::AuthConfig::default(),
            transport: musterbox_config::TransportConfig::default(),
            diagnostics: musterbox_config::DiagnosticsConfig::default(),
        };
        let unvalidated = UnvalidatedConfig::new(raw);
        unvalidated.validate(ValidationMode::Standard).unwrap()
    }

    #[test]
    fn initialize_sdk() {
        let config = valid_config();
        let sdk = MusterBoxSdk::initialize(config);
        assert!(sdk.is_ok());
    }

    #[test]
    fn start_and_shutdown() {
        let config = valid_config();
        let sdk = MusterBoxSdk::initialize(config).unwrap();
        assert!(sdk.start().is_ok());
        assert!(sdk.shutdown(ShutdownMode::Graceful).is_ok());
    }

    #[test]
    fn double_start_fails() {
        let config = valid_config();
        let sdk = MusterBoxSdk::initialize(config).unwrap();
        assert!(sdk.start().is_ok());
        let second = sdk.start();
        assert!(second.is_err());
        let _ = sdk.shutdown(ShutdownMode::Immediate);
    }

    #[test]
    fn status_after_initialize() {
        let config = valid_config();
        let sdk = MusterBoxSdk::initialize(config).unwrap();
        let status = sdk.status();
        assert!(!status.session_authenticated);
    }

    #[test]
    fn submit_event_requires_start() {
        let config = valid_config();
        let sdk = MusterBoxSdk::initialize(config).unwrap();
        let result = sdk.submit_event("test.event", b"{}");
        assert!(result.is_err());
    }

    #[test]
    fn submit_and_poll() {
        let config = valid_config();
        let sdk = MusterBoxSdk::initialize(config).unwrap();
        sdk.start().unwrap();
        let evt = sdk.submit_event("test.event", b"{}").unwrap();
        assert!(!evt.to_string().is_empty());
        let _events = sdk.poll_events(10);
        sdk.shutdown(ShutdownMode::Graceful).unwrap();
    }

    #[test]
    fn authenticate_and_logout() {
        use musterbox_session::{AuthSuccess, Authenticator, LoginRequest, SessionCredentials};
        use std::future::Future;
        use std::pin::Pin;

        struct MockAuth;
        impl Authenticator for MockAuth {
            fn login<'a>(
                &'a self,
                request: &'a LoginRequest,
                game_id: &'a str,
            ) -> Pin<
                Box<
                    dyn Future<Output = Result<AuthSuccess, musterbox_session::SessionError>>
                        + Send
                        + 'a,
                >,
            > {
                Box::pin(async move {
                    Ok(AuthSuccess {
                        credentials: SessionCredentials::new(
                            format!("access:{}", request.identifier),
                            "refresh-token".into(),
                            None,
                            game_id.to_string(),
                            300_000,
                            3_600_000,
                        ),
                        requires_otp: false,
                        user: serde_json::json!({ "id": "u1" }),
                        message: Some("Login successful".into()),
                    })
                })
            }
            fn refresh<'a>(
                &'a self,
                refresh_token: &'a str,
                game_id: &'a str,
            ) -> Pin<
                Box<
                    dyn Future<Output = Result<SessionCredentials, musterbox_session::SessionError>>
                        + Send
                        + 'a,
                >,
            > {
                Box::pin(async move {
                    Ok(SessionCredentials::new(
                        format!("new-access:{refresh_token}"),
                        format!("new-refresh:{refresh_token}"),
                        None,
                        game_id.to_string(),
                        300_000,
                        3_600_000,
                    ))
                })
            }
            fn logout<'a>(
                &'a self,
                _access_token: &'a str,
                _device_id: Option<&'a str>,
            ) -> Pin<
                Box<dyn Future<Output = Result<(), musterbox_session::SessionError>> + Send + 'a>,
            > {
                Box::pin(async { Ok(()) })
            }
        }

        let config = valid_config();
        let sdk = MusterBoxSdk::initialize_with_authenticator(config, Arc::new(MockAuth)).unwrap();
        sdk.start().unwrap();
        let success = sdk
            .authenticate("player@example.com", "hunter2")
            .expect("mock login succeeds");
        assert_eq!(success.user["id"], "u1");
        assert!(sdk.session_status().authenticated);
        assert!(!sdk.session_status().session_id.is_empty());
        assert!(sdk.logout().is_ok());
        assert!(!sdk.session_status().authenticated);
        assert!(sdk.session_status().session_id.is_empty());
        sdk.shutdown(ShutdownMode::Graceful).unwrap();
    }

    #[test]
    fn tick_manual_mode() {
        let config = valid_config();
        let sdk = MusterBoxSdk::initialize(config).unwrap();
        sdk.start().unwrap();
        let budget = TickBudget::default();
        let result = sdk.tick(budget).unwrap();
        assert_eq!(result.commands_processed, 0);
        sdk.shutdown(ShutdownMode::Graceful).unwrap();
    }

    #[test]
    fn session_status() {
        let config = valid_config();
        let sdk = MusterBoxSdk::initialize(config).unwrap();
        let status = sdk.session_status();
        assert!(!status.authenticated);
        assert_eq!(status.game_id, "test-game");
    }

    #[test]
    fn invalid_event_empty_type() {
        let config = valid_config();
        let sdk = MusterBoxSdk::initialize(config).unwrap();
        sdk.start().unwrap();
        let result = sdk.submit_event("", b"{}");
        assert!(result.is_err());
        sdk.shutdown(ShutdownMode::Graceful).unwrap();
    }

    #[test]
    fn invalid_event_empty_payload() {
        let config = valid_config();
        let sdk = MusterBoxSdk::initialize(config).unwrap();
        sdk.start().unwrap();
        let result = sdk.submit_event("test.event", b"");
        assert!(result.is_err());
        sdk.shutdown(ShutdownMode::Graceful).unwrap();
    }

    #[test]
    fn sdk_error_codes_are_distinct() {
        let codes = [
            SdkErrorCode::InitializationFailed,
            SdkErrorCode::NotRunning,
            SdkErrorCode::AlreadyRunning,
            SdkErrorCode::InvalidConfig,
            SdkErrorCode::PipelineFull,
            SdkErrorCode::ShutdownTimeout,
            SdkErrorCode::InvalidStateTransition,
            SdkErrorCode::SessionNotAuthenticated,
            SdkErrorCode::EventTooLarge,
            SdkErrorCode::InvalidEventPayload,
            SdkErrorCode::ManualTickRequired,
            SdkErrorCode::ThreadedModeRequired,
            SdkErrorCode::InternalError,
        ];
        let values: Vec<&str> = codes.iter().map(SdkErrorCode::code_str).collect();
        let unique: std::collections::HashSet<&str> = values.iter().copied().collect();
        assert_eq!(values.len(), unique.len());
    }

    #[test]
    fn diagnostics_json() {
        let config = valid_config();
        let sdk = MusterBoxSdk::initialize(config).unwrap();
        let diag = sdk.diagnostics_json();
        assert!(diag.is_object());
    }

    #[test]
    fn concurrent_access() {
        let config = valid_config();
        let sdk = std::sync::Arc::new(MusterBoxSdk::initialize(config).unwrap());
        sdk.start().unwrap();

        let mut handles = Vec::new();
        for i in 0..4 {
            let s = std::sync::Arc::clone(&sdk);
            handles.push(std::thread::spawn(move || {
                let _ = s.submit_event(&format!("event.{}", i), b"{}");
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        assert!(sdk.poll_events(10).len() <= 10);
        sdk.shutdown(ShutdownMode::Graceful).unwrap();
    }
}
