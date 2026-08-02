#![allow(clippy::unwrap_used, clippy::expect_used)]

// Static boundary enforcement for the MusterBox SDK (ADR-077 / ADR-078).
//
// These tests do not touch the network. They scan the *product* SDK crates
// (`musterbox-sdk`, `musterbox-client`) and fail the build if any forbidden
// capability appears in their public API or modules:
//
//   1. local Solana transaction construction / signing,
//   2. local tournament or match resolution logic,
//   3. seed phrase / mnemonic handling (MPC-only mandate).
//
// The `musterbox-e2e` harness is deliberately excluded: it is test tooling that
// exercises the backend's real withdrawal flow against a throwaway dev validator.

use std::path::{Path, PathBuf};

fn workspace_root() -> PathBuf {
    let mut dir = std::env::current_dir().unwrap();
    loop {
        let sdk_src = dir.join("crates/musterbox-sdk/src");
        if sdk_src.is_dir() {
            return dir;
        }
        assert!(
            dir.pop(),
            "could not locate workspace root from {}",
            std::env::current_dir().unwrap().display()
        );
    }
}

fn product_sdk_dirs(root: &Path) -> Vec<PathBuf> {
    ["crates/musterbox-sdk/src", "crates/musterbox-client/src"]
        .iter()
        .map(|rel| root.join(rel))
        .filter(|p| p.is_dir())
        .collect()
}

fn rs_files_in(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in std::fs::read_dir(&current).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    if hb.len() < nb.len() {
        return false;
    }
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let idx = start + pos;
        let before_ok = idx == 0 || !is_word_char(haystack[..idx].chars().next_back().unwrap());
        let after = idx + nb.len();
        let after_ok =
            after >= hb.len() || !is_word_char(haystack[after..].chars().next().unwrap());
        if before_ok && after_ok {
            return true;
        }
        start = idx + 1;
    }
    false
}

fn find_violations(files: &[PathBuf], needles: &[&str], case_insensitive: bool) -> Vec<String> {
    let mut out = Vec::new();
    for file in files {
        let content = std::fs::read_to_string(file).unwrap();
        for (line_no, line) in content.lines().enumerate() {
            let hay = if case_insensitive {
                line.to_lowercase()
            } else {
                line.to_string()
            };
            if needles.iter().any(|n| {
                contains_word(
                    &hay,
                    &if case_insensitive {
                        n.to_lowercase()
                    } else {
                        (*n).to_string()
                    },
                )
            }) {
                out.push(format!(
                    "{}:{}: {}",
                    file.display(),
                    line_no + 1,
                    line.trim()
                ));
            }
        }
    }
    out
}

#[test]
fn local_signing_is_rejected_by_absence() {
    let root = workspace_root();
    let files = product_sdk_dirs(&root)
        .iter()
        .flat_map(|d| rs_files_in(d))
        .collect::<Vec<_>>();
    assert!(!files.is_empty(), "product SDK source dirs not found");
    let violations = find_violations(
        &files,
        &[
            "Keypair",
            "partial_sign",
            "sign_transaction",
            "Transaction",
            "solana_sdk",
        ],
        false,
    );
    assert!(
        violations.is_empty(),
        "local transaction signing primitives leaked into the product SDK:\n{}",
        violations.join("\n")
    );
}

#[test]
fn tournament_construction_is_rejected_by_absence() {
    let root = workspace_root();
    let files = product_sdk_dirs(&root)
        .iter()
        .flat_map(|d| rs_files_in(d))
        .collect::<Vec<_>>();
    assert!(!files.is_empty(), "product SDK source dirs not found");
    let violations = find_violations(
        &files,
        &[
            "tournament",
            "bracket",
            "match_outcome",
            "resolve_match",
            "prize_distribution",
        ],
        true,
    );
    assert!(
        violations.is_empty(),
        "tournament/match resolution logic leaked into the product SDK:\n{}",
        violations.join("\n")
    );
}

#[test]
fn seed_phrase_terminology_is_absent() {
    let root = workspace_root();
    let files = product_sdk_dirs(&root)
        .iter()
        .flat_map(|d| rs_files_in(d))
        .collect::<Vec<_>>();
    assert!(!files.is_empty(), "product SDK source dirs not found");
    let violations = find_violations(&files, &["seed", "mnemonic", "phrase", "keypair"], true);
    assert!(
        violations.is_empty(),
        "retired seed-phrase / keypair terminology leaked into the product SDK:\n{}",
        violations.join("\n")
    );
}
