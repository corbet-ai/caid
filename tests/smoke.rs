// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! Smoke tests: the built binary answers `--version` and `--help`.

use std::process::Command;

#[test]
fn version_starts_with_caid() {
    let output = Command::new(env!("CARGO_BIN_EXE_caid"))
        .arg("--version")
        .output()
        .expect("run caid --version");
    assert!(output.status.success(), "--version did not succeed");
    let stdout = String::from_utf8(output.stdout).expect("stdout is utf8");
    assert!(
        stdout.starts_with("caid "),
        "unexpected --version: {stdout:?}"
    );
}

#[test]
fn help_mentions_datasets() {
    let output = Command::new(env!("CARGO_BIN_EXE_caid"))
        .arg("--help")
        .output()
        .expect("run caid --help");
    assert!(output.status.success(), "--help did not succeed");
    let stdout = String::from_utf8(output.stdout).expect("stdout is utf8");
    assert!(stdout.contains("Datasets"), "unexpected --help: {stdout:?}");
    assert!(
        stdout.contains(
            "Datasets for the cai family: declared dataset manifests, content checks and pointers"
        ),
        "unexpected --help: {stdout:?}"
    );
}
