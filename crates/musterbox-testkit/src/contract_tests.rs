use std::sync::Arc;
use std::time::Instant;

use musterbox_sdk::{MusterBoxSdk, ShutdownMode, TickBudget};

use crate::fixture_generator::FixtureGenerator;
use crate::mock_authenticator::MockAuthenticator;

/// Initialize an SDK with an offline mock authenticator so session tests run
/// without a live backend.
fn initialize_offline(config: musterbox_config::ValidatedConfig) -> Result<MusterBoxSdk, String> {
    MusterBoxSdk::initialize_with_authenticator(config, Arc::new(MockAuthenticator::new()))
        .map_err(|e| format!("initialization failed: {e}"))
}

#[derive(Debug, Clone)]
pub struct ContractTestResult {
    pub name: String,
    pub passed: bool,
    pub message: String,
    pub duration_ms: u64,
}

pub struct ContractTestSuite {
    pub name: String,
    pub tests: Vec<Box<dyn Fn() -> ContractTestResult + Send + Sync>>,
}

pub struct ContractTestRunner {
    suites: Vec<ContractTestSuite>,
}

impl ContractTestRunner {
    pub fn new() -> Self {
        let mut runner = Self { suites: Vec::new() };
        runner.register_default_suites();
        runner
    }

    fn register_default_suites(&mut self) {
        self.suites.push(ContractTestSuite {
            name: "sdk_lifecycle".into(),
            tests: vec![
                Box::new(test_sdk_initialization),
                Box::new(test_sdk_lifecycle),
            ],
        });

        self.suites.push(ContractTestSuite {
            name: "event_pipeline".into(),
            tests: vec![
                Box::new(test_event_submission),
                Box::new(test_event_polling),
            ],
        });

        self.suites.push(ContractTestSuite {
            name: "session_management".into(),
            tests: vec![
                Box::new(test_session_authentication),
                Box::new(test_session_logout),
            ],
        });

        self.suites.push(ContractTestSuite {
            name: "error_handling".into(),
            tests: vec![
                Box::new(test_error_handling),
                Box::new(test_config_validation),
            ],
        });

        self.suites.push(ContractTestSuite {
            name: "concurrency".into(),
            tests: vec![Box::new(test_concurrent_access)],
        });
    }

    pub fn run_all(&self) -> Vec<ContractTestResult> {
        let mut results = Vec::new();
        for suite in &self.suites {
            results.extend(self.run_suite_impl(suite));
        }
        results
    }

    pub fn run_suite(&self, name: &str) -> Vec<ContractTestResult> {
        for suite in &self.suites {
            if suite.name == name {
                return self.run_suite_impl(suite);
            }
        }
        vec![ContractTestResult {
            name: format!("suite:{name}"),
            passed: false,
            message: format!("suite '{name}' not found"),
            duration_ms: 0,
        }]
    }

    pub fn run_named(&self, name: &str) -> Option<ContractTestResult> {
        for suite in &self.suites {
            for test_fn in &suite.tests {
                let result = test_fn();
                if result.name == name {
                    return Some(result);
                }
            }
        }
        None
    }

    #[allow(clippy::unused_self)]
    fn run_suite_impl(&self, suite: &ContractTestSuite) -> Vec<ContractTestResult> {
        let mut results = Vec::new();
        for test_fn in &suite.tests {
            let result = test_fn();
            results.push(result);
        }
        results
    }

    pub fn summary(&self, results: &[ContractTestResult]) -> String {
        let total = results.len();
        let passed = results.iter().filter(|r| r.passed).count();
        let failed = total - passed;
        let total_duration: u64 = results.iter().map(|r| r.duration_ms).sum();

        let mut s = format!(
            "Contract tests: {passed}/{total} passed, {failed} failed ({total_duration}ms total)\n"
        );
        for result in results {
            let icon = if result.passed { "PASS" } else { "FAIL" };
            s.push_str(&format!(
                "  [{icon}] {} ({}ms)\n",
                result.name, result.duration_ms
            ));
            if !result.passed {
                s.push_str(&format!("        {}\n", result.message));
            }
        }
        s
    }
}

impl Default for ContractTestRunner {
    fn default() -> Self {
        Self::new()
    }
}

fn run_test(name: &str, f: impl FnOnce() -> Result<(), String>) -> ContractTestResult {
    let start = Instant::now();
    match f() {
        Ok(()) => ContractTestResult {
            name: name.to_string(),
            passed: true,
            message: "ok".into(),
            duration_ms: start.elapsed().as_millis() as u64,
        },
        Err(e) => ContractTestResult {
            name: name.to_string(),
            passed: false,
            message: e,
            duration_ms: start.elapsed().as_millis() as u64,
        },
    }
}

fn test_sdk_initialization() -> ContractTestResult {
    run_test("sdk_initialization", || {
        let config = FixtureGenerator::generate_validated_config();
        let sdk =
            MusterBoxSdk::initialize(config).map_err(|e| format!("initialization failed: {e}"))?;
        let status = sdk.status();
        assert!(
            !status.session_authenticated,
            "should not be authenticated after init"
        );
        Ok(())
    })
}

fn test_sdk_lifecycle() -> ContractTestResult {
    run_test("sdk_lifecycle", || {
        let config = FixtureGenerator::generate_validated_config();
        let sdk =
            MusterBoxSdk::initialize(config).map_err(|e| format!("initialization failed: {e}"))?;
        sdk.start().map_err(|e| format!("start failed: {e}"))?;
        sdk.shutdown(ShutdownMode::Graceful)
            .map_err(|e| format!("shutdown failed: {e}"))?;
        Ok(())
    })
}

fn test_event_submission() -> ContractTestResult {
    run_test("event_submission", || {
        let config = FixtureGenerator::generate_validated_config();
        let sdk =
            MusterBoxSdk::initialize(config).map_err(|e| format!("initialization failed: {e}"))?;
        sdk.start().map_err(|e| format!("start failed: {e}"))?;
        let event_id = sdk
            .submit_event("test.event", b"{}")
            .map_err(|e| format!("submit failed: {e}"))?;
        assert!(!event_id.to_string().is_empty(), "event id is empty");
        sdk.shutdown(ShutdownMode::Graceful)
            .map_err(|e| format!("shutdown failed: {e}"))?;
        Ok(())
    })
}

fn test_event_polling() -> ContractTestResult {
    run_test("event_polling", || {
        let config = FixtureGenerator::generate_validated_config();
        let sdk =
            MusterBoxSdk::initialize(config).map_err(|e| format!("initialization failed: {e}"))?;
        sdk.start().map_err(|e| format!("start failed: {e}"))?;
        sdk.submit_event("poll.test", b"{}")
            .map_err(|e| format!("submit failed: {e}"))?;
        let budget = TickBudget::default();
        sdk.tick(budget).map_err(|e| format!("tick failed: {e}"))?;
        let events = sdk.poll_events(10);
        assert!(!events.is_empty(), "expected at least one event");
        sdk.shutdown(ShutdownMode::Graceful)
            .map_err(|e| format!("shutdown failed: {e}"))?;
        Ok(())
    })
}

fn test_session_authentication() -> ContractTestResult {
    run_test("session_authentication", || {
        let config = FixtureGenerator::generate_validated_config();
        let sdk = initialize_offline(config)?;
        sdk.start().map_err(|e| format!("start failed: {e}"))?;
        let success = sdk
            .authenticate("fixture@example.com", "fixture-password")
            .map_err(|e| format!("authenticate failed: {e}"))?;
        assert_eq!(success.user["id"], "mock-user");
        let status = sdk.session_status();
        assert!(status.authenticated, "should be authenticated");
        sdk.shutdown(ShutdownMode::Graceful)
            .map_err(|e| format!("shutdown failed: {e}"))?;
        Ok(())
    })
}

fn test_session_logout() -> ContractTestResult {
    run_test("session_logout", || {
        let config = FixtureGenerator::generate_validated_config();
        let sdk = initialize_offline(config)?;
        sdk.start().map_err(|e| format!("start failed: {e}"))?;
        sdk.authenticate("fixture@example.com", "fixture-password")
            .map_err(|e| format!("authenticate failed: {e}"))?;
        assert!(sdk.session_status().authenticated);
        sdk.logout().map_err(|e| format!("logout failed: {e}"))?;
        assert!(
            !sdk.session_status().authenticated,
            "should not be authenticated after logout"
        );
        sdk.shutdown(ShutdownMode::Graceful)
            .map_err(|e| format!("shutdown failed: {e}"))?;
        Ok(())
    })
}

fn test_error_handling() -> ContractTestResult {
    run_test("error_handling", || {
        let config = FixtureGenerator::generate_validated_config();
        let sdk =
            MusterBoxSdk::initialize(config).map_err(|e| format!("initialization failed: {e}"))?;

        let err = sdk.submit_event("test", b"{}").unwrap_err();
        assert!(
            !err.to_string().is_empty(),
            "error message should not be empty"
        );

        sdk.start().map_err(|e| format!("start failed: {e}"))?;
        let err = sdk.submit_event("", b"{}").unwrap_err();
        assert!(err.to_string().contains("MBX-SDK-010"));

        let err = sdk.submit_event("test", b"").unwrap_err();
        assert!(err.to_string().contains("MBX-SDK-010"));

        sdk.shutdown(ShutdownMode::Graceful)
            .map_err(|e| format!("shutdown failed: {e}"))?;
        Ok(())
    })
}

fn test_config_validation() -> ContractTestResult {
    run_test("config_validation", || {
        let config = FixtureGenerator::generate_config();
        let result = config.validate(musterbox_config::ValidationMode::Standard);
        assert!(!result.has_errors(), "config should be valid");

        let validated = FixtureGenerator::generate_validated_config();
        let inner = validated.inner();
        assert_eq!(inner.game.game_id, "fixture-test-game");
        assert!(inner.sdk.event_queue_capacity > 0);
        Ok(())
    })
}

fn test_concurrent_access() -> ContractTestResult {
    run_test("concurrent_access", || {
        let config = FixtureGenerator::generate_validated_config();
        let sdk = std::sync::Arc::new(
            MusterBoxSdk::initialize(config).map_err(|e| format!("initialization failed: {e}"))?,
        );
        sdk.start().map_err(|e| format!("start failed: {e}"))?;

        let mut handles = Vec::new();
        for i in 0..4 {
            let s = std::sync::Arc::clone(&sdk);
            handles.push(std::thread::spawn(move || {
                let _ = s.submit_event(&format!("event.{i}"), b"{}");
            }));
        }
        for h in handles {
            h.join().map_err(|_| "thread join failed".to_string())?;
        }

        sdk.shutdown(ShutdownMode::Graceful)
            .map_err(|e| format!("shutdown failed: {e}"))?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runner_creates_default_suites() {
        let runner = ContractTestRunner::new();
        let results = runner.run_all();
        assert!(!results.is_empty(), "should have tests");
    }

    #[test]
    fn run_suite_returns_results_for_valid_suite() {
        let runner = ContractTestRunner::new();
        let results = runner.run_suite("sdk_lifecycle");
        assert!(!results.is_empty());
    }

    #[test]
    fn run_suite_returns_error_for_invalid_suite() {
        let runner = ContractTestRunner::new();
        let results = runner.run_suite("nonexistent");
        assert_eq!(results.len(), 1);
        assert!(!results[0].passed);
    }

    #[test]
    fn run_named_finds_test() {
        let runner = ContractTestRunner::new();
        let result = runner.run_named("sdk_initialization");
        assert!(result.is_some());
    }

    #[test]
    fn run_named_returns_none_for_unknown() {
        let runner = ContractTestRunner::new();
        let result = runner.run_named("nonexistent_test");
        assert!(result.is_none());
    }

    #[test]
    fn summary_includes_all_results() {
        let runner = ContractTestRunner::new();
        let results = runner.run_all();
        let summary = runner.summary(&results);
        assert!(summary.contains("Contract tests:"));
    }

    #[test]
    fn summary_counts_passed_and_failed() {
        let results = vec![
            ContractTestResult {
                name: "pass".into(),
                passed: true,
                message: "ok".into(),
                duration_ms: 10,
            },
            ContractTestResult {
                name: "fail".into(),
                passed: false,
                message: "error".into(),
                duration_ms: 5,
            },
        ];
        let runner = ContractTestRunner::new();
        let summary = runner.summary(&results);
        assert!(summary.contains("1/2 passed"));
        assert!(summary.contains("1 failed"));
    }

    #[test]
    fn run_test_returns_passed_result() {
        let result = run_test("test_passes", || Ok(()));
        assert!(result.passed);
        assert_eq!(result.name, "test_passes");
    }

    #[test]
    fn run_test_returns_failed_result() {
        let result = run_test("test_fails", || Err("something went wrong".into()));
        assert!(!result.passed);
        assert_eq!(result.message, "something went wrong");
    }

    #[test]
    fn contract_test_result_debug() {
        let result = ContractTestResult {
            name: "test".into(),
            passed: true,
            message: "ok".into(),
            duration_ms: 42,
        };
        let debug = format!("{result:?}");
        assert!(debug.contains("test"));
    }
}
