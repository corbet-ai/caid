// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! Dataset manifest: strict `dataset.toml` parsing and digest verification.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// One payload file declared in a dataset manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileEntry {
    /// Path relative to the dataset directory.
    pub path: String,
    /// Lowercase hex SHA-256 digest of the file contents.
    pub sha256: String,
    /// Size of the file in bytes.
    pub bytes: u64,
}

/// A dataset as declared by its `dataset.toml` manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dataset {
    /// Dataset identifier; must equal the directory name.
    pub id: String,
    /// Human-readable title (may be empty).
    #[serde(default)]
    pub title: String,
    /// The bucket kind this dataset serves.
    pub kind: String,
    /// SPDX-style licence identifier of the data.
    pub license: String,
    /// True when the data is not for publication.
    pub private: bool,
    /// Where the data came from (a name or an `https://` URL).
    pub source: String,
    /// Payload files, at least one.
    pub files: Vec<FileEntry>,
    /// Directory holding `dataset.toml`; filled from the filesystem, never the file.
    #[serde(skip)]
    pub dir: PathBuf,
}

/// One verification problem found for one payload file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    /// Manifest path of the offending file.
    pub path: String,
    /// Exactly one of `"missing"`, `"size"` or `"digest"`.
    pub problem: String,
}

fn dir_name(dir: &Path) -> String {
    dir.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| dir.display().to_string())
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn is_regular_contained_file(dir: &Path, rel: &str) -> bool {
    let mut cur = dir.to_path_buf();
    let mut parts = Path::new(rel).components().peekable();
    let mut saw_any = false;
    while let Some(comp) = parts.next() {
        let Component::Normal(name) = comp else {
            return false;
        };
        saw_any = true;
        cur.push(name);
        let Ok(meta) = std::fs::symlink_metadata(&cur) else {
            return false;
        };
        let ft = meta.file_type();
        if parts.peek().is_some() {
            if !ft.is_dir() {
                return false;
            }
        } else if !ft.is_file() {
            return false;
        }
    }
    saw_any
}

fn valid_digest(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

fn valid_path(path: &str) -> bool {
    if path.is_empty() || path.contains('\\') {
        return false;
    }
    let p = Path::new(path);
    if p.is_absolute() {
        return false;
    }
    p.components().all(|c| !matches!(c, Component::ParentDir))
}

fn is_manifest_itself(path: &str) -> bool {
    let parts: Vec<String> = Path::new(path)
        .components()
        .filter_map(|c| match c {
            Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    parts.len() == 1 && parts[0] == "dataset.toml"
}

impl Dataset {
    /// Parse manifest text for the dataset in `dir`, following the house
    /// pattern: parse, fill `dir` from the filesystem, then validate.
    pub fn parse(dir: &Path, text: &str) -> Result<Dataset> {
        let name = dir_name(dir);
        let mut dataset: Dataset =
            toml::from_str(text).with_context(|| format!("dataset {name}"))?;
        dataset.dir = dir.to_path_buf();

        if !valid_id(&dataset.id) {
            bail!(
                "dataset {}: id {:?} must be non-empty lowercase ASCII letters, digits, hyphen or underscore",
                dataset.id,
                dataset.id
            );
        }
        if dataset.id != name {
            bail!(
                "dataset {name}: id {:?} does not match directory name {:?}",
                dataset.id,
                name
            );
        }
        if dataset.kind.trim().is_empty() {
            bail!("dataset {}: kind must be non-empty", dataset.id);
        }
        if dataset.license.trim().is_empty() {
            bail!("dataset {}: license must be non-empty", dataset.id);
        }
        if dataset.source.trim().is_empty() {
            bail!("dataset {}: source must be non-empty", dataset.id);
        }
        if dataset.source.starts_with('/') {
            bail!(
                "dataset {}: source must not be a local absolute path",
                dataset.id
            );
        }
        if dataset.files.is_empty() {
            bail!("dataset {}: files must have at least one entry", dataset.id);
        }

        let mut seen: HashSet<String> = HashSet::new();
        for entry in &dataset.files {
            if !valid_path(&entry.path) {
                bail!(
                    "dataset {}: files path {:?} must be a non-empty relative path without '..' or backslash",
                    dataset.id,
                    entry.path
                );
            }
            if is_manifest_itself(&entry.path) {
                bail!(
                    "dataset {}: files path {:?} must not be dataset.toml itself",
                    dataset.id,
                    entry.path
                );
            }
            if !valid_digest(&entry.sha256) {
                bail!(
                    "dataset {}: files sha256 for path {:?} must be exactly 64 lowercase hex characters",
                    dataset.id,
                    entry.path
                );
            }
            if !seen.insert(entry.path.clone()) {
                bail!(
                    "dataset {}: files path {:?} is duplicated",
                    dataset.id,
                    entry.path
                );
            }
        }
        Ok(dataset)
    }

    /// Read `<dir>/dataset.toml` and parse it.
    pub fn load(dir: &Path) -> Result<Dataset> {
        let name = dir_name(dir);
        let manifest_path = dir.join("dataset.toml");
        let meta = std::fs::symlink_metadata(&manifest_path)
            .with_context(|| format!("dataset {name}: cannot read dataset.toml"))?;
        if !meta.file_type().is_file() {
            bail!("dataset {name}: dataset.toml must be a regular file");
        }
        let text = std::fs::read_to_string(&manifest_path)
            .with_context(|| format!("dataset {name}: cannot read dataset.toml"))?;
        Self::parse(dir, &text)
    }

    /// Recompute digests over the payload files and report mismatches in
    /// manifest order. A clean dataset returns an empty vec.
    pub fn verify(&self) -> Vec<Mismatch> {
        let mut mismatches = Vec::new();
        for entry in &self.files {
            if !is_regular_contained_file(&self.dir, &entry.path) {
                mismatches.push(Mismatch {
                    path: entry.path.clone(),
                    problem: "missing".to_string(),
                });
                continue;
            }
            let full = self.dir.join(&entry.path);
            match Self::digest_of(&full) {
                Err(_) => mismatches.push(Mismatch {
                    path: entry.path.clone(),
                    problem: "missing".to_string(),
                }),
                // Size is checked first; the digest is not compared on mismatch.
                Ok((_hex, count)) if count != entry.bytes => mismatches.push(Mismatch {
                    path: entry.path.clone(),
                    problem: "size".to_string(),
                }),
                Ok((hex, _)) if hex != entry.sha256 => mismatches.push(Mismatch {
                    path: entry.path.clone(),
                    problem: "digest".to_string(),
                }),
                Ok(_) => {}
            }
        }
        mismatches
    }

    /// Stream a file through SHA-256, returning `(hex_lowercase_sha256, byte_count)`.
    pub fn digest_of(path: &Path) -> Result<(String, u64)> {
        let mut file =
            File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
        let mut hasher = Sha256::new();
        let mut buffer = [0_u8; 8192];
        let mut count: u64 = 0;
        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
            count += n as u64;
        }
        Ok((hex_lower(&hasher.finalize()), count))
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}
