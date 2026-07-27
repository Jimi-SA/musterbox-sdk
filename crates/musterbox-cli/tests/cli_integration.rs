#![allow(clippy::panic)]

use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn version_command_succeeds() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.arg("version")
        .assert()
        .success()
        .stdout(predicate::str::contains("MusterBox SDK"));
}

#[test]
fn workspace_info_command_succeeds() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.arg("workspace-info")
        .assert()
        .success()
        .stdout(predicate::str::contains("DISCONNECTED_BY_DESIGN"));
}

#[test]
fn config_generate_succeeds() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.args(["config", "generate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("schema_version = 1"));
}

#[test]
fn config_generate_custom_version() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.args(["config", "generate", "--schema-version", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("schema_version = 1"));
}

#[test]
fn config_schema_succeeds() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.args(["config", "schema"])
        .assert()
        .success()
        .stdout(predicate::str::contains("$schema"));
}

#[test]
fn config_validate_missing_file_fails() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.args([
        "config",
        "validate",
        "--file",
        "/nonexistent/musterbox.toml",
    ])
    .assert()
    .failure()
    .stdout(predicate::str::contains("not found"));
}

#[test]
fn config_inspect_missing_file_fails() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.args(["config", "inspect", "--file", "/nonexistent/musterbox.toml"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("not found"));
}

// ── Protocol CLI tests ────────────────────────────────────────

#[test]
fn protocol_version_command_succeeds() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.args(["protocol", "version"])
        .assert()
        .success()
        .stdout(predicate::str::contains("MusterBox Protocol"))
        .stdout(predicate::str::contains("1.0"));
}

#[test]
fn protocol_registry_command_succeeds() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.args(["protocol", "registry"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Message Registry"))
        .stdout(predicate::str::contains("sdk.initialize"))
        .stdout(predicate::str::contains("game.created"));
}

#[test]
fn protocol_validate_valid_fixture_succeeds() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/protocol/v1/valid/01-command-sdk-initialize.json"
    );
    cmd.args(["protocol", "validate", "--file", fixture])
        .assert()
        .success()
        .stdout(predicate::str::contains("PASSED"));
}

#[test]
fn protocol_validate_invalid_fixture_fails() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/protocol/v1/invalid/02-empty-message-id.json"
    );
    cmd.args(["protocol", "validate", "--file", fixture])
        .assert()
        .failure()
        .stdout(predicate::str::contains("FAILED"));
}

#[test]
fn protocol_validate_missing_file_fails() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.args(["protocol", "validate", "--file", "/nonexistent/file.json"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("not found"));
}

#[test]
fn protocol_inspect_succeeds() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/protocol/v1/valid/01-command-sdk-initialize.json"
    );
    cmd.args(["protocol", "inspect", "--file", fixture])
        .assert()
        .success()
        .stdout(predicate::str::contains("Message Inspection"))
        .stdout(predicate::str::contains("Protocol version"));
}

#[test]
fn protocol_canonicalize_succeeds() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/protocol/v1/valid/01-command-sdk-initialize.json"
    );
    cmd.args(["protocol", "canonicalize", "--file", fixture])
        .assert()
        .success()
        .stdout(predicate::str::contains("protocol_version"));
}

#[test]
fn protocol_fingerprint_succeeds() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/protocol/v1/valid/01-command-sdk-initialize.json"
    );
    cmd.args(["protocol", "fingerprint", "--file", fixture])
        .assert()
        .success()
        .stdout(predicate::str::contains("SHA-256:"));
}

#[test]
fn protocol_schema_succeeds() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.args(["protocol", "schema"])
        .assert()
        .success()
        .stdout(predicate::str::contains("$schema"));
}

#[test]
fn protocol_negotiate_compatible() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.args([
        "protocol",
        "negotiate",
        "--local-versions",
        "1.0",
        "--remote-versions",
        "1.0",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("COMPATIBLE"))
    .stdout(predicate::str::contains("1.0"));
}

#[test]
fn protocol_negotiate_incompatible() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.args([
        "protocol",
        "negotiate",
        "--local-versions",
        "1.0",
        "--remote-versions",
        "2.0",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("INCOMPATIBLE"));
}

#[test]
fn protocol_negotiate_multi_version() {
    let Ok(mut cmd) = Command::cargo_bin("musterbox") else {
        panic!("failed to build CLI binary");
    };
    cmd.args([
        "protocol",
        "negotiate",
        "--local-versions",
        "1.0,1.1",
        "--remote-versions",
        "1.0,1.1,1.2",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("COMPATIBLE"))
    .stdout(predicate::str::contains("1.1"));
}
