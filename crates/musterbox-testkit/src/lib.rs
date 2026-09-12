#![allow(
    dead_code,
    clippy::panic,
    clippy::module_name_repetitions,
    clippy::must_use_candidate,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::doc_markdown,
    clippy::too_many_arguments,
    clippy::missing_const_for_fn,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::significant_drop_tightening,
    clippy::redundant_closure_for_method_calls,
    clippy::map_clone,
    clippy::manual_string_new,
    clippy::unreadable_literal,
    clippy::empty_line_after_doc_comments,
    clippy::format_push_string,
    clippy::single_match_else,
    clippy::if_not_else,
    clippy::wildcard_imports,
    clippy::redundant_clone,
    clippy::map_unwrap_or,
    clippy::use_self,
    clippy::needless_pass_by_value,
    clippy::unnecessary_wraps,
    clippy::items_after_statements,
    clippy::option_if_let_else,
    clippy::default_constructed_unit_structs,
    clippy::new_without_default,
    clippy::return_self_not_must_use
)]

pub mod contract_tests;
pub mod deterministic_session;
pub mod failure_simulator;
pub mod fake_server;
pub mod fixture_generator;
pub mod headless_server;
pub mod mock_authenticator;
pub mod mock_http;
pub mod mock_websocket;
pub mod runtime_harness;
pub mod storage_harness;

pub use contract_tests::{ContractTestResult, ContractTestRunner, ContractTestSuite};
pub use deterministic_session::DeterministicSession;
pub use failure_simulator::{FailureAction, FailureCondition, FailureSimulator};
pub use fake_server::{FakeServer, FakeServerConfig, FakeServerHandle};
pub use fixture_generator::{ConfigFixture, EventFixture, FixtureGenerator, SessionFixture};
pub use headless_server::{HeadlessServer, HeadlessServerConfig, HeadlessServerHandle};
pub use mock_authenticator::MockAuthenticator;
pub use mock_http::MockHttpTransport;
pub use mock_websocket::MockWebSocketTransport;
pub use runtime_harness::{
    EventSequenceAssert, ManualClockControl, QueueSaturationHelper, RuntimeTestHarness,
};
pub use storage_harness::StorageTestHarness;
