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
