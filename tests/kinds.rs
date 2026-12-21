// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! `caid check --kinds`: a dataset's kind must be an id of `caip`'s kind
//! vocabulary.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn vocabulary(dir: &Path) -> PathBuf {
    let path = dir.join("kinds.toml");
    fs::write(
        &path,
        "[[kind]]\nid = \"closed-set-decision\"\nlabel = \"Closed-Set Decision\"\nshape = \"understand\"\nmodalities_in = [\"text\"]\nmodalities_out = [\"structured\"]\norigin = \"ours\"\nwhy = \"one option from a fixed set\"\n",
    )
    .expect("write vocabulary");
    path
}

fn check(root: &Path, kinds: Option<&Path>, json: bool) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_caid"));
    command.arg("check").arg("--root").arg(root);
    if let Some(kinds) = kinds {
        command.arg("--kinds").arg(kinds);
    }
    if json {
        command.arg("--json");
    }
    command.output().expect("run caid")
}

/// A copy of the seed dataset with its kind replaced.
fn seed_with_kind(root: &Path, kind: &str) {
    let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("datasets/triage-titles-20");
    let dir = root.join("triage-titles-20");
    fs::create_dir(&dir).expect("dataset dir");
    for name in ["titles.csv", "labels.csv"] {
        fs::copy(seed.join(name), dir.join(name)).expect("copy payload");
    }
    let manifest = fs::read_to_string(seed.join("dataset.toml")).expect("seed manifest");
    let manifest: String = manifest
        .lines()
        .map(|line| {
            if line.starts_with("kind = ") {
                format!("kind = \"{kind}\"\n")
            } else {
                format!("{line}\n")
            }
        })
        .collect();
    fs::write(dir.join("dataset.toml"), manifest).expect("write manifest");
}

#[test]
fn the_seed_dataset_has_an_adopted_kind() {
    let dir = TempDir::new().unwrap();
    let kinds = vocabulary(dir.path());
    let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("datasets");
    let out = check(&seed, Some(&kinds), false);
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn a_kind_outside_the_vocabulary_is_a_problem() {
    let dir = TempDir::new().unwrap();
    let kinds = vocabulary(dir.path());
    let root = TempDir::new().unwrap();
    seed_with_kind(root.path(), "decide");

    let out = check(root.path(), Some(&kinds), true);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let report: Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(report["problems"], 1);
    assert_eq!(report["datasets"][0]["ok"], false);
    assert_eq!(report["datasets"][0]["files"], 2);
    assert_eq!(
        report["datasets"][0]["problems"][0],
        serde_json::json!({ "path": "dataset.toml", "problem": "kind" })
    );

    let out = check(root.path(), Some(&kinds), false);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("FAIL triage-titles-20: dataset.toml kind"),
        "{text}"
    );

    // Without a vocabulary the kind is a free token.
    let out = check(root.path(), None, false);
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn an_unusable_vocabulary_is_a_usage_error() {
    let dir = TempDir::new().unwrap();
    let empty = dir.path().join("empty.toml");
    fs::write(&empty, "").expect("write");
    let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("datasets");
    for kinds in [dir.path().join("absent.toml"), empty] {
        let out = check(&seed, Some(&kinds), true);
        assert_eq!(out.status.code(), Some(2), "{kinds:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
        assert!(out.stderr.starts_with(b"caid: "), "{out:?}");
    }
}
