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
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::significant_drop_tightening,
    clippy::useless_vec,
    clippy::redundant_clone,
    clippy::map_unwrap_or
)]

pub mod contract;
pub mod credential_store;
pub mod credentials;
pub mod error;
pub mod jwt;
pub mod redact;
pub mod refresh;
pub mod session;

#[cfg(feature = "native")]
pub mod auth;

pub use contract::{
    AUTH_LOGIN_PATH, AUTH_LOGOUT_PATH, AUTH_VALIDATE_PATH, AuthSuccess,
    DEFAULT_REFRESH_TOKEN_LIFETIME_MS, LoginRequest, LoginResponse, RefreshResponse,
};
pub use credential_store::{CredentialStore, EphemeralCredentialStore, InMemoryCredentialStore};
pub use credentials::SessionCredentials;
pub use error::{SessionError, SessionErrorCode};
pub use redact::RedactedToken;
pub use refresh::RefreshCoordinator;
pub use session::SessionManager;

#[cfg(feature = "native")]
pub use auth::{AuthDefaults, Authenticator, BackendAuthClient, BackendTokenRefresher};
