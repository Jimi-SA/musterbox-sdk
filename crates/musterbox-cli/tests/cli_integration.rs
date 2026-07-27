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
