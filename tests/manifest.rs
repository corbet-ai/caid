// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! Manifest parsing and verification tests.

use std::path::{Path, PathBuf};

use caid::manifest::Dataset;
use tempfile::TempDir;

/// A minimal valid manifest text; `digest`/`bytes` are computed by the
/// caller at run time and interpolated, never hard-coded.
fn manifest_text(id: &str, title: Option<&str>, path: &str, digest: &str, bytes: u64) -> String {
    let title_line = title.map_or_else(String::new, |t| format!("title = \"{t}\"\n"));
    format!(
        "id = \"{id}\"\n{title_line}kind = \"decide\"\nlicense = \"MIT\"\nprivate = true\nsource = \"unit-test\"\n\n[[files]]\npath = '{path}'\nsha256 = \"{digest}\"\nbytes = {bytes}\n"
    )
}

/// Create `<tmp>/sample-set/` holding `data.txt` with `content`; return
/// (dir path, its real digest, content len).
fn make_dataset(tmp: &TempDir, content: &[u8]) -> (PathBuf, String, u64) {
    let dir = tmp.path().join("sample-set");
    std::fs::create_dir(&dir).expect("create dataset dir");
    let payload = dir.join("data.txt");
    std::fs::write(&payload, content).expect("write payload");
    let (digest, bytes) = Dataset::digest_of(&payload).expect("digest payload");
    (dir, digest, bytes)
}

fn write_manifest(dir: &Path, text: &str) {
    std::fs::write(dir.join("dataset.toml"), text).expect("write manifest");
}

fn error_text(result: anyhow::Result<Dataset>) -> String {
    format!("{:#}", result.expect_err("expected parse error"))
}

fn a_digest() -> String {
    // 64 lowercase hex characters, assembled at run time.
    let one = "a";
    one.repeat(64)
}

#[test]
fn parses_valid_manifest() {
    let tmp = TempDir::new().expect("tempdir");
    let content = b"hello dataset\n";
    let (dir, digest, bytes) = make_dataset(&tmp, content);
    write_manifest(
        &dir,
        &manifest_text("sample-set", Some("Sample"), "data.txt", &digest, bytes),
    );

    let dataset = Dataset::load(&dir).expect("load valid manifest");
    assert_eq!(dataset.id, "sample-set");
    assert_eq!(dataset.title, "Sample");
    assert_eq!(dataset.dir, dir);
    assert!(dataset.verify().is_empty());
}

#[test]
fn rejects_unknown_field() {
    let tmp = TempDir::new().expect("tempdir");
    let dir = tmp.path().join("sample-set");
    std::fs::create_dir(&dir).expect("create dataset dir");
    let mut text = manifest_text("sample-set", None, "data.txt", &a_digest(), 1);
    text.push_str("surprise = \"x\"\n");

    let msg = error_text(Dataset::parse(&dir, &text));
    assert!(msg.contains("sample-set"), "error names dataset: {msg}");
}

#[test]
fn rejects_id_directory_mismatch() {
    let tmp = TempDir::new().expect("tempdir");
    let dir = tmp.path().join("sample-set");
    std::fs::create_dir(&dir).expect("create dataset dir");
    let text = manifest_text("other-set", None, "data.txt", &a_digest(), 1);

    let msg = error_text(Dataset::parse(&dir, &text));
    assert!(
        msg.contains("does not match directory name"),
        "mismatch named: {msg}"
    );
    assert!(msg.contains("sample-set"), "error names dataset: {msg}");
}

#[test]
fn rejects_absolute_and_parent_paths() {
    let tmp = TempDir::new().expect("tempdir");
    let dir = tmp.path().join("sample-set");
    std::fs::create_dir(&dir).expect("create dataset dir");

    for bad in ["/etc/passwd", "../escape.txt", "sub\\win.txt"] {
        let text = manifest_text("sample-set", None, bad, &a_digest(), 1);
        let msg = error_text(Dataset::parse(&dir, &text));
        assert!(msg.contains("sample-set"), "error names dataset: {msg}");
        assert!(
            msg.contains("without '..' or backslash"),
            "expected path validation error: {msg}"
        );
    }
}

#[test]
fn rejects_bad_digest_shape() {
    let tmp = TempDir::new().expect("tempdir");
    let dir = tmp.path().join("sample-set");
    std::fs::create_dir(&dir).expect("create dataset dir");

    let upper = "A".repeat(64);
    for bad in [upper.as_str(), "abcd"] {
        let text = manifest_text("sample-set", None, "data.txt", bad, 1);
        let msg = error_text(Dataset::parse(&dir, &text));
        assert!(msg.contains("sample-set"), "error names dataset: {msg}");
    }
}

#[test]
fn rejects_duplicate_paths() {
    let tmp = TempDir::new().expect("tempdir");
    let dir = tmp.path().join("sample-set");
    std::fs::create_dir(&dir).expect("create dataset dir");
    let digest = a_digest();
    let text = format!(
        "id = \"sample-set\"\nkind = \"decide\"\nlicense = \"MIT\"\nprivate = true\nsource = \"unit-test\"\n\n[[files]]\npath = \"data.txt\"\nsha256 = \"{digest}\"\nbytes = 1\n\n[[files]]\npath = \"data.txt\"\nsha256 = \"{digest}\"\nbytes = 1\n"
    );

    let msg = error_text(Dataset::parse(&dir, &text));
    assert!(msg.contains("sample-set"), "error names dataset: {msg}");
}

#[test]
fn rejects_itself_as_payload() {
    let tmp = TempDir::new().expect("tempdir");
    let dir = tmp.path().join("sample-set");
    std::fs::create_dir(&dir).expect("create dataset dir");
    let text = manifest_text("sample-set", None, "dataset.toml", &a_digest(), 1);

    let msg = error_text(Dataset::parse(&dir, &text));
    assert!(msg.contains("sample-set"), "error names dataset: {msg}");
}

#[test]
fn rejects_empty_files() {
    let tmp = TempDir::new().expect("tempdir");
    let dir = tmp.path().join("sample-set");
    std::fs::create_dir(&dir).expect("create dataset dir");
    let text = "id = \"sample-set\"\nkind = \"decide\"\nlicense = \"MIT\"\nprivate = true\nsource = \"unit-test\"\nfiles = []\n";

    let msg = error_text(Dataset::parse(&dir, text));
    assert!(msg.contains("sample-set"), "error names dataset: {msg}");
}

#[test]
fn rejects_uppercase_id() {
    let tmp = TempDir::new().expect("tempdir");
    let dir = tmp.path().join("Sample-Set");
    std::fs::create_dir(&dir).expect("create dataset dir");
    let text = manifest_text("Sample-Set", None, "data.txt", &a_digest(), 1);

    let msg = error_text(Dataset::parse(&dir, &text));
    assert!(msg.contains("Sample-Set"), "error names dataset: {msg}");
}

#[test]
fn verify_detects_tamper() {
    let tmp = TempDir::new().expect("tempdir");
    let content = b"hello dataset\n";
    let (dir, digest, bytes) = make_dataset(&tmp, content);
    write_manifest(
        &dir,
        &manifest_text("sample-set", None, "data.txt", &digest, bytes),
    );
    let dataset = Dataset::load(&dir).expect("load valid manifest");
    assert!(dataset.verify().is_empty());

    let payload = dir.join("data.txt");

    // Flip one byte (same length) -> digest mismatch.
    let mut tampered = content.to_vec();
    tampered[0] ^= 0xff;
    std::fs::write(&payload, &tampered).expect("rewrite payload");
    let mismatches = dataset.verify();
    assert_eq!(mismatches.len(), 1);
    assert_eq!(mismatches[0].path, "data.txt");
    assert_eq!(mismatches[0].problem, "digest");

    // Truncate -> size mismatch (checked before digest).
    std::fs::write(&payload, &content[..content.len() - 1]).expect("truncate payload");
    let mismatches = dataset.verify();
    assert_eq!(mismatches.len(), 1);
    assert_eq!(mismatches[0].problem, "size");

    // Delete -> missing.
    std::fs::remove_file(&payload).expect("delete payload");
    let mismatches = dataset.verify();
    assert_eq!(mismatches.len(), 1);
    assert_eq!(mismatches[0].problem, "missing");
}

#[cfg(unix)]
#[test]
fn verify_rejects_symlink_payload_and_symlink_dir() {
    use std::os::unix::fs::symlink;

    let tmp = TempDir::new().expect("tempdir");
    let outside = tmp.path().join("outside.txt");
    std::fs::write(&outside, b"external-data\n").expect("write outside");
    let (digest, bytes) = Dataset::digest_of(&outside).expect("digest outside");

    // Case A: payload file is a symlink to outside the dataset directory.
    let dir = tmp.path().join("sample-set");
    std::fs::create_dir(&dir).expect("create dataset dir");
    symlink(&outside, dir.join("data.txt")).expect("symlink payload");
    write_manifest(
        &dir,
        &manifest_text("sample-set", None, "data.txt", &digest, bytes),
    );
    let dataset = Dataset::load(&dir).expect("load dataset");
    let mismatches = dataset.verify();
    assert_eq!(mismatches.len(), 1);
    assert_eq!(mismatches[0].path, "data.txt");
    assert_eq!(mismatches[0].problem, "missing");

    // Case B: intermediate directory is a symlink to outside the dataset directory.
    let outside_dir = tmp.path().join("outside-dir");
    std::fs::create_dir(&outside_dir).expect("create outside dir");
    std::fs::write(outside_dir.join("data.txt"), b"external-data\n").expect("write nested file");
    symlink(&outside_dir, dir.join("sub")).expect("symlink subdir");
    write_manifest(
        &dir,
        &manifest_text("sample-set", None, "sub/data.txt", &digest, bytes),
    );
    let nested = Dataset::load(&dir).expect("load nested dataset");
    let mismatches = nested.verify();
    assert_eq!(mismatches.len(), 1);
    assert_eq!(mismatches[0].path, "sub/data.txt");
    assert_eq!(mismatches[0].problem, "missing");

    // Case C: dataset.toml itself is a symlink.
    let sym_dir = tmp.path().join("sym-set");
    std::fs::create_dir(&sym_dir).expect("create sym-set");
    let ext_manifest = tmp.path().join("ext.toml");
    std::fs::write(
        &ext_manifest,
        manifest_text("sym-set", None, "data.txt", &digest, bytes),
    )
    .expect("write external manifest");
    symlink(&ext_manifest, sym_dir.join("dataset.toml")).expect("symlink manifest");
    assert!(Dataset::load(&sym_dir).is_err());
}
