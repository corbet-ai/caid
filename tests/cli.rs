// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! Integration tests for the `caid` CLI.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use caid::manifest::Dataset;
use serde_json::Value;
use tempfile::TempDir;

fn caid() -> Command {
    Command::new(env!("CARGO_BIN_EXE_caid"))
}

fn run(args: &[&str]) -> std::process::Output {
    caid().args(args).output().expect("run caid")
}

fn stdout(output: &std::process::Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout utf8")
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr utf8")
}

fn manifest_text(
    id: &str,
    title: &str,
    kind: &str,
    private: bool,
    source: &str,
    files: &[(&str, &str, u64)],
) -> String {
    let mut out = String::new();
    out.push_str(&format!("id = \"{id}\"\n"));
    out.push_str(&format!("title = \"{title}\"\n"));
    out.push_str(&format!("kind = \"{kind}\"\n"));
    out.push_str("license = \"MIT\"\n");
    out.push_str(&format!("private = {private}\n"));
    out.push_str(&format!("source = \"{source}\"\n"));
    for (path, digest, bytes) in files {
        out.push_str("\n[[files]]\n");
        out.push_str(&format!("path = \"{path}\"\n"));
        out.push_str(&format!("sha256 = \"{digest}\"\n"));
        out.push_str(&format!("bytes = {bytes}\n"));
    }
    out
}

fn make_dataset(
    root: &Path,
    id: &str,
    title: &str,
    kind: &str,
    private: bool,
    payload_name: &str,
    content: &[u8],
) -> PathBuf {
    let dir = root.join(id);
    fs::create_dir_all(&dir).expect("create dataset dir");
    let payload = dir.join(payload_name);
    fs::write(&payload, content).expect("write payload");
    let (digest, bytes) = Dataset::digest_of(&payload).expect("digest payload");
    let text = manifest_text(
        id,
        title,
        kind,
        private,
        "unit-test",
        &[(payload_name, &digest, bytes)],
    );
    fs::write(dir.join("dataset.toml"), text).expect("write manifest");
    dir
}

#[test]
fn check_ok_and_json() {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path().join("datasets");
    fs::create_dir(&root).expect("create root");
    make_dataset(
        &root, "demo-set", "Demo", "decide", true, "data.txt", b"hello\n",
    );

    let human = run(&["--root", root.to_str().unwrap(), "check"]);
    assert_eq!(human.status.code(), Some(0), "human status: {human:?}");
    let out = stdout(&human);
    assert!(
        out.contains("ok demo-set (1 files)"),
        "unexpected stdout: {out:?}"
    );
    assert!(
        out.contains("checked 1 datasets, 0 problems"),
        "unexpected stdout: {out:?}"
    );

    let json = run(&["--root", root.to_str().unwrap(), "check", "--json"]);
    assert_eq!(json.status.code(), Some(0), "json status: {json:?}");
    let value: Value = serde_json::from_str(&stdout(&json)).expect("parse json");
    assert_eq!(value["checked"], 1);
    assert_eq!(value["problems"], 0);
    assert_eq!(value["datasets"][0]["id"], "demo-set");
    assert_eq!(value["datasets"][0]["ok"], true);
    assert_eq!(value["datasets"][0]["files"], 1);
    assert_eq!(value["datasets"][0]["problems"], serde_json::json!([]));
}

#[test]
fn check_detects_tamper_exit1() {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path().join("datasets");
    fs::create_dir(&root).expect("create root");
    let dir = make_dataset(
        &root, "demo-set", "Demo", "decide", true, "data.txt", b"hello\n",
    );

    let payload = dir.join("data.txt");
    let mut content = fs::read(&payload).expect("read payload");
    content[0] ^= 0xff;
    fs::write(&payload, &content).expect("tamper payload");

    let human = run(&["--root", root.to_str().unwrap(), "check"]);
    assert_eq!(human.status.code(), Some(1), "human status: {human:?}");
    let out = stdout(&human);
    assert!(
        out.contains("FAIL demo-set: data.txt digest"),
        "unexpected stdout: {out:?}"
    );

    let json = run(&["--root", root.to_str().unwrap(), "check", "--json"]);
    assert_eq!(json.status.code(), Some(1), "json status: {json:?}");
    let value: Value = serde_json::from_str(&stdout(&json)).expect("parse json");
    assert_eq!(value["problems"], 1);
    assert_eq!(
        value["datasets"][0]["problems"][0],
        serde_json::json!({"path":"data.txt","problem":"digest"})
    );
}

#[test]
fn check_missing_dataset_exit2() {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path().join("datasets");
    fs::create_dir(&root).expect("create root");

    let output = run(&[
        "--root",
        root.to_str().unwrap(),
        "check",
        "--dataset",
        "nope",
    ]);
    assert_eq!(output.status.code(), Some(2), "status: {output:?}");
    let err = stderr(&output);
    assert!(
        err.contains("caid: dataset nope: no dataset.toml"),
        "unexpected stderr: {err:?}"
    );
}

#[test]
fn check_missing_root_exit2() {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path().join("no-such-root");

    let output = run(&["--root", root.to_str().unwrap(), "check"]);
    assert_eq!(output.status.code(), Some(2), "status: {output:?}");
    let err = stderr(&output);
    assert!(err.starts_with("caid: "), "unexpected stderr: {err:?}");
    assert!(
        err.contains("cannot read root") || err.to_lowercase().contains("no such"),
        "unexpected stderr: {err:?}"
    );
}

#[test]
fn check_skips_non_dataset_dirs() {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path().join("datasets");
    fs::create_dir(&root).expect("create root");
    make_dataset(
        &root, "demo-set", "Demo", "decide", true, "data.txt", b"hello\n",
    );
    fs::create_dir(root.join("not-a-dataset")).expect("create stray dir");

    let output = run(&["--root", root.to_str().unwrap(), "check"]);
    assert_eq!(output.status.code(), Some(0), "status: {output:?}");
    let out = stdout(&output);
    assert!(out.contains("ok demo-set (1 files)"), "stdout: {out:?}");
    assert!(
        out.contains("checked 1 datasets, 0 problems"),
        "stdout: {out:?}"
    );
    assert!(!out.contains("not-a-dataset"), "stdout: {out:?}");
}

#[test]
fn check_reports_bad_manifest_exit1() {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path().join("datasets");
    fs::create_dir(&root).expect("create root");
    let bad = root.join("broken-set");
    fs::create_dir(&bad).expect("create bad dir");
    fs::write(bad.join("dataset.toml"), "this is not = [valid\n").expect("write bad manifest");

    let human = run(&["--root", root.to_str().unwrap(), "check"]);
    assert_eq!(human.status.code(), Some(1), "status: {human:?}");
    let out = stdout(&human);
    assert!(
        out.contains("FAIL broken-set: dataset.toml manifest"),
        "stdout: {out:?}"
    );

    let json = run(&["--root", root.to_str().unwrap(), "check", "--json"]);
    assert_eq!(json.status.code(), Some(1), "json status: {json:?}");
    let value: Value = serde_json::from_str(&stdout(&json)).expect("parse json");
    assert_eq!(value["problems"], 1);
    assert_eq!(
        value["datasets"][0]["problems"][0],
        serde_json::json!({"path":"dataset.toml","problem":"manifest"})
    );
}

#[test]
fn list_filters() {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path().join("datasets");
    fs::create_dir(&root).expect("create root");
    make_dataset(&root, "beta-set", "Beta", "learn", false, "b.txt", b"bb\n");
    make_dataset(
        &root,
        "alpha-set",
        "Alpha",
        "decide",
        true,
        "a.txt",
        b"aaa\n",
    );

    // broken manifest dir should be reported and skipped
    let bad = root.join("broken-set");
    fs::create_dir(&bad).expect("create bad dir");
    fs::write(bad.join("dataset.toml"), "nope = [\n").expect("write bad manifest");

    let human = run(&["--root", root.to_str().unwrap(), "list"]);
    assert_eq!(human.status.code(), Some(0), "status: {human:?}");
    let out = stdout(&human);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "stdout: {out:?}");
    assert!(
        lines[0].starts_with("alpha-set\tdecide\t"),
        "stdout: {out:?}"
    );
    assert!(lines[1].starts_with("beta-set\tlearn\t"), "stdout: {out:?}");
    assert!(lines[0].contains("\tprivate\tAlpha"), "stdout: {out:?}");
    assert!(lines[1].contains("\tpublic\tBeta"), "stdout: {out:?}");
    let err = stderr(&human);
    assert!(err.contains("caid: broken-set:"), "stderr: {err:?}");
    assert!(
        err.contains("caid: skipped 1 unparseable manifests"),
        "stderr: {err:?}"
    );

    let kind = run(&["--root", root.to_str().unwrap(), "list", "--kind", "decide"]);
    assert_eq!(kind.status.code(), Some(0), "status: {kind:?}");
    let out = stdout(&kind);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 1, "stdout: {out:?}");
    assert!(lines[0].starts_with("alpha-set\t"), "stdout: {out:?}");

    let private_only = run(&["--root", root.to_str().unwrap(), "list", "--private"]);
    assert_eq!(
        private_only.status.code(),
        Some(0),
        "status: {private_only:?}"
    );
    let out = stdout(&private_only);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 1, "stdout: {out:?}");
    assert!(lines[0].starts_with("alpha-set\t"), "stdout: {out:?}");

    let public_only = run(&["--root", root.to_str().unwrap(), "list", "--no-private"]);
    assert_eq!(
        public_only.status.code(),
        Some(0),
        "status: {public_only:?}"
    );
    let out = stdout(&public_only);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 1, "stdout: {out:?}");
    assert!(lines[0].starts_with("beta-set\t"), "stdout: {out:?}");

    let json = run(&["--root", root.to_str().unwrap(), "list", "--json"]);
    assert_eq!(json.status.code(), Some(0), "status: {json:?}");
    let value: Value = serde_json::from_str(&stdout(&json)).expect("parse json");
    let arr = value.as_array().expect("json array");
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0]["id"], "alpha-set");
    assert_eq!(arr[0]["kind"], "decide");
    assert_eq!(arr[0]["private"], true);
    assert_eq!(arr[0]["files"], 1);
    assert_eq!(arr[0]["bytes"], 4);
    assert_eq!(arr[0]["source"], "unit-test");
    assert_eq!(arr[1]["id"], "beta-set");
    assert_eq!(arr[1]["kind"], "learn");
    assert_eq!(arr[1]["private"], false);
    assert_eq!(arr[1]["files"], 1);
    assert_eq!(arr[1]["bytes"], 3);
    // skipped line still goes to stderr in json mode per contract
    let err = stderr(&json);
    assert!(
        err.contains("caid: skipped 1 unparseable manifests"),
        "stderr: {err:?}"
    );
}

#[test]
fn check_dataset_rejects_traversal_and_absolute_id() {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path().join("datasets");
    fs::create_dir(&root).expect("create root");
    let outside = make_dataset(
        tmp.path(),
        "outside-set",
        "Outside",
        "decide",
        true,
        "data.txt",
        b"hello\n",
    );

    let traversal = run(&[
        "--root",
        root.to_str().unwrap(),
        "check",
        "--dataset",
        "../outside-set",
    ]);
    assert_eq!(
        traversal.status.code(),
        Some(2),
        "stdout: {:?} stderr: {:?}",
        stdout(&traversal),
        stderr(&traversal)
    );
    assert!(stderr(&traversal).starts_with("caid: "));
    assert!(!stdout(&traversal).contains("ok outside-set"));

    let absolute = run(&[
        "--root",
        root.to_str().unwrap(),
        "check",
        "--dataset",
        outside.to_str().unwrap(),
    ]);
    assert_eq!(
        absolute.status.code(),
        Some(2),
        "stdout: {:?} stderr: {:?}",
        stdout(&absolute),
        stderr(&absolute)
    );
    assert!(stderr(&absolute).starts_with("caid: "));
    assert!(!stdout(&absolute).contains("ok outside-set"));

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, root.join("outside-set"))
            .expect("create dataset symlink");
        let sym = run(&[
            "--root",
            root.to_str().unwrap(),
            "check",
            "--dataset",
            "outside-set",
        ]);
        assert_eq!(
            sym.status.code(),
            Some(2),
            "stdout: {:?} stderr: {:?}",
            stdout(&sym),
            stderr(&sym)
        );
        assert!(stderr(&sym).starts_with("caid: "));
        assert!(!stdout(&sym).contains("ok outside-set"));
    }
}
