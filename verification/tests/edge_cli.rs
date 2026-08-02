//! Edge-case verification — musterbox-cli binary (16 tests).
//!
//! Invokes the compiled `musterbox` CLI binary as a subprocess and verifies
//! exit codes and output across every major command family.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn cli_binary() -> &'static PathBuf {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        let root = workspace_root();
        let build = Command::new("cargo")
            .args(["build", "--quiet"])
            .args(["-p", "musterbox-cli", "--bin", "musterbox"])
            .current_dir(&root)
            .output()
            .expect("failed to launch cargo build");
        assert!(
            build.status.success(),
            "cargo build of musterbox-cli failed: {}",
            String::from_utf8_lossy(&build.stderr)
        );
        let bin = root.join("target/debug/musterbox");
        assert!(bin.exists(), "expected binary at {}", bin.display());
        bin
    })
}

fn run_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(cli_binary().as_os_str())
        .args(args)
        .current_dir(dir)
        .output()
        .expect("failed to spawn musterbox")
}

fn run(args: &[&str]) -> Output {
    Command::new(cli_binary().as_os_str())
        .args(args)
        .current_dir(workspace_root())
        .output()
        .expect("failed to spawn musterbox")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn tmpdir() -> tempfile::TempDir {
    tempfile::tempdir().expect("tempdir")
}

const MINIMAL_TOML: &str = "schema_version = 1\n\n[game]\ngame_id = \"cli-test\"\n";

const VALID_MESSAGE_JSON: &str = r#"{
  "protocol_version": { "major": 1, "minor": 0 },
  "message_id": "cli-msg-1",
  "category": "event",
  "created_at": "2026-01-01T00:00:00Z"
}"#;

#[test]
fn version_prints_sdk_info() {
    let out = run(&["version"]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("MusterBox SDK"));
    assert!(text.contains("SDK version:"));
}

#[test]
fn version_flag_matches_subcommand() {
    let out = run(&["--version"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("0.1.0"));
}

#[test]
fn help_lists_expected_subcommands() {
    let out = run(&["--help"]);
    assert!(out.status.success());
    let text = stdout(&out);
    for cmd in ["init", "doctor", "validate", "certify", "testkit", "security", "protocol", "config", "diagnostics", "pipeline", "web-socket", "session", "transport", "sdk", "package", "build"] {
        assert!(text.contains(cmd), "help missing subcommand '{cmd}'");
    }
}

#[test]
fn no_args_exits_with_usage() {
    let out = run(&[]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("Usage") || stderr(&out).contains("musterbox"));
}

#[test]
fn unknown_subcommand_rejected() {
    let out = run(&["frobnicate"]);
    assert!(!out.status.success());
}

#[test]
fn config_generate_outputs_toml() {
    let out = run(&["config", "generate"]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("schema_version"));
    assert!(text.contains("[game]"));
}

#[test]
fn config_schema_outputs_json() {
    let out = run(&["config", "schema"]);
    assert!(out.status.success());
    let value: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("schema JSON");
    assert!(value.get("properties").is_some());
}

#[test]
fn config_validate_valid_file() {
    let dir = tmpdir();
    std::fs::write(dir.path().join("musterbox.toml"), MINIMAL_TOML).unwrap();
    let out = run_in(dir.path(), &["config", "validate"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("PASSED"));
}

#[test]
fn config_validate_missing_file_fails() {
    let dir = tmpdir();
    let out = run_in(dir.path(), &["config", "validate"]);
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn config_inspect_shows_fingerprint() {
    let dir = tmpdir();
    std::fs::write(dir.path().join("musterbox.toml"), MINIMAL_TOML).unwrap();
    let out = run_in(dir.path(), &["config", "inspect"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("fingerprint:"));
}

#[test]
fn validate_valid_file_reports_valid() {
    let dir = tmpdir();
    std::fs::write(dir.path().join("musterbox.toml"), MINIMAL_TOML).unwrap();
    let out = run_in(dir.path(), &["validate"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("VALID"));
}

#[test]
fn validate_missing_file_fails() {
    let dir = tmpdir();
    let out = run_in(dir.path(), &["validate"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stdout(&out).contains("Error") || stdout(&out).contains("not found"));
}

#[test]
fn validate_invalid_file_fails() {
    let dir = tmpdir();
    std::fs::write(dir.path().join("musterbox.toml"), "this is not toml ==").unwrap();
    let out = run_in(dir.path(), &["validate"]);
    assert!(!out.status.success());
}

#[test]
fn protocol_version_prints_current() {
    let out = run(&["protocol", "version"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("1.0"));
}

#[test]
fn protocol_registry_lists_kinds() {
    let out = run(&["protocol", "registry"]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("sdk.initialize"));
    assert!(text.contains("event.submit"));
}

#[test]
fn protocol_validate_valid_message() {
    let dir = tmpdir();
    std::fs::write(dir.path().join("msg.json"), VALID_MESSAGE_JSON).unwrap();
    let out = run_in(dir.path(), &["protocol", "validate", "--file", "msg.json"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("PASSED"));
}

#[test]
fn protocol_validate_invalid_message_fails() {
    let dir = tmpdir();
    std::fs::write(
        dir.path().join("bad.json"),
        r#"{"protocol_version":{"major":2,"minor":0},"message_id":"x"}"#,
    )
    .unwrap();
    let out = run_in(dir.path(), &["protocol", "validate", "--file", "bad.json"]);
    assert!(!out.status.success());
    assert!(stdout(&out).contains("FAILED"));
}

#[test]
fn protocol_fingerprint_computes_sha256() {
    let dir = tmpdir();
    std::fs::write(dir.path().join("msg.json"), VALID_MESSAGE_JSON).unwrap();
    let out = run_in(dir.path(), &["protocol", "fingerprint", "--file", "msg.json"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("SHA-256:"));
}

#[test]
fn protocol_negotiate_compatible_and_incompatible() {
    let ok = run(&["protocol", "negotiate", "--local-versions", "1.0,1.1", "--remote-versions", "1.0"]);
    assert!(ok.status.success());
    assert!(stdout(&ok).contains("COMPATIBLE"));
    let bad = run(&["protocol", "negotiate", "--local-versions", "1.0", "--remote-versions", "2.0"]);
    assert!(bad.status.success());
    assert!(stdout(&bad).contains("INCOMPATIBLE"));
}

#[test]
fn sdk_version_and_abi_commands() {
    let v = run(&["sdk", "version"]);
    assert!(v.status.success());
    assert!(stdout(&v).contains("1.0"));
    let abi = run(&["sdk", "abi-version"]);
    assert!(abi.status.success());
}

#[test]
fn workspace_info_lists_crates() {
    let out = run(&["workspace-info"]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("musterbox-core"));
    assert!(text.contains("musterbox-protocol"));
}

#[test]
fn doctor_reports_environment() {
    let out = run(&["doctor"]);
    assert!(out.status.code().is_some_and(|c| c <= 1));
    assert!(!stdout(&out).is_empty());
}

#[test]
fn diagnostics_health_runs() {
    let out = run(&["diagnostics", "health"]);
    assert!(out.status.code().is_some_and(|c| c <= 1));
}

#[test]
fn testkit_contracts_help_exits_zero() {
    let out = run(&["testkit", "run-contracts", "--help"]);
    assert!(out.status.success());
}
