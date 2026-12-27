// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! CLI support: discovery, checking, listing and output formatting.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use caip::KindEntry;
use serde::Serialize;

use crate::manifest::{Dataset, Mismatch};

/// One problem reported for a dataset.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ProblemEntry {
    pub path: String,
    pub problem: String,
}

/// Outcome of checking one dataset directory.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DatasetOutcome {
    pub id: String,
    pub ok: bool,
    pub files: usize,
    pub problems: Vec<ProblemEntry>,
}

/// Whole-root check report.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CheckReport {
    pub datasets: Vec<DatasetOutcome>,
    pub checked: usize,
    pub problems: usize,
}

/// One entry in a `caid list` listing.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ListEntry {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub private: bool,
    pub files: usize,
    pub bytes: u64,
    pub source: String,
}

fn dir_name(dir: &Path) -> String {
    dir.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| dir.display().to_string())
}

fn first_line(msg: &str) -> &str {
    msg.lines().next().unwrap_or(msg)
}

fn manifest_error_first_line(err: &anyhow::Error, dirname: &str) -> String {
    // Prefer the root cause first line: it avoids echoing the intermediate
    // "dataset <name>" context that Dataset::load adds, and for TOML parse
    // errors the first line carries position but no file content.
    let root = err
        .chain()
        .last()
        .map(|e| e.to_string())
        .unwrap_or_else(|| format!("{err:#}"));
    let line = first_line(&root).to_string();
    let prefix = format!("dataset {dirname}: ");
    if let Some(stripped) = line.strip_prefix(&prefix) {
        return stripped.to_string();
    }
    line
}

/// Discover immediate subdirectories of `root` that contain `dataset.toml`,
/// sorted by directory file name. Root IO errors propagate.
pub fn discover(root: &Path) -> Result<Vec<PathBuf>> {
    let mut entries: Vec<PathBuf> = Vec::new();
    let read_dir =
        fs::read_dir(root).with_context(|| format!("cannot read root {}", root.display()))?;
    for entry in read_dir {
        let entry = entry.with_context(|| format!("cannot read root {}", root.display()))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .with_context(|| format!("cannot read root {}", root.display()))?;
        let has_regular_manifest =
            fs::symlink_metadata(path.join("dataset.toml")).is_ok_and(|m| m.file_type().is_file());
        if file_type.is_dir() && has_regular_manifest {
            entries.push(path);
        }
    }
    entries.sort_by(|a, b| {
        a.file_name()
            .unwrap_or_default()
            .cmp(b.file_name().unwrap_or_default())
    });
    Ok(entries)
}

/// Check one dataset directory. A manifest parse/load failure is reported as a
/// single `manifest` problem for that dataset (not as an error return). With
/// `kinds` (`caip`'s vocabulary), a kind that is no id of it is a `kind`
/// problem.
pub fn check_one(dir: &Path, kinds: Option<&[KindEntry]>) -> DatasetOutcome {
    let id = dir_name(dir);
    match Dataset::load(dir) {
        Ok(dataset) => {
            let unknown_kind =
                kinds.is_some_and(|kinds| !kinds.iter().any(|kind| kind.id == dataset.kind));
            let mut problems: Vec<ProblemEntry> = unknown_kind
                .then(|| ProblemEntry {
                    path: "dataset.toml".to_string(),
                    problem: "kind".to_string(),
                })
                .into_iter()
                .collect();
            problems.extend(dataset.verify().into_iter().map(problem_entry));
            DatasetOutcome {
                id: dataset.id,
                ok: problems.is_empty(),
                files: dataset.files.len(),
                problems,
            }
        }
        Err(_err) => DatasetOutcome {
            id,
            ok: false,
            files: 0,
            problems: vec![ProblemEntry {
                path: "dataset.toml".to_string(),
                problem: "manifest".to_string(),
            }],
        },
    }
}

fn problem_entry(mismatch: Mismatch) -> ProblemEntry {
    ProblemEntry {
        path: mismatch.path,
        problem: mismatch.problem,
    }
}

/// Result of attempting to load a dataset for listing.
pub enum ListLoad {
    Entry(ListEntry),
    Unparseable { dirname: String, error: String },
}

/// Load one dataset directory for listing. Parse failures are returned as
/// `ListLoad::Unparseable` with the first line of the error.
pub fn list_one(dir: &Path) -> ListLoad {
    let dirname = dir_name(dir);
    match Dataset::load(dir) {
        Ok(dataset) => {
            let bytes = dataset.files.iter().map(|f| f.bytes).sum();
            ListLoad::Entry(ListEntry {
                id: dataset.id,
                kind: dataset.kind,
                title: dataset.title,
                private: dataset.private,
                files: dataset.files.len(),
                bytes,
                source: dataset.source,
            })
        }
        Err(err) => ListLoad::Unparseable {
            error: manifest_error_first_line(&err, &dirname),
            dirname,
        },
    }
}

/// Print a human check report to stdout. Returns (checked, problems).
pub fn print_check_human(outcomes: &[DatasetOutcome]) {
    for outcome in outcomes {
        if outcome.ok {
            println!("ok {} ({} files)", outcome.id, outcome.files);
        } else {
            for problem in &outcome.problems {
                println!("FAIL {}: {} {}", outcome.id, problem.path, problem.problem);
            }
        }
    }
    let total_problems: usize = outcomes.iter().map(|o| o.problems.len()).sum();
    println!(
        "checked {} datasets, {} problems",
        outcomes.len(),
        total_problems
    );
}

/// Build a `CheckReport` from outcomes.
pub fn build_report(outcomes: Vec<DatasetOutcome>) -> CheckReport {
    let problems = outcomes.iter().map(|o| o.problems.len()).sum();
    let checked = outcomes.len();
    CheckReport {
        datasets: outcomes,
        checked,
        problems,
    }
}

/// Print a JSON check report to stdout.
pub fn print_check_json(report: &CheckReport) -> Result<()> {
    println!("{}", serde_json::to_string(report)?);
    Ok(())
}

/// Print a human list to stdout.
pub fn print_list_human(entries: &[ListEntry]) {
    for entry in entries {
        let privacy = if entry.private { "private" } else { "public" };
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            entry.id, entry.kind, entry.files, entry.bytes, privacy, entry.title
        );
    }
}

/// Print a JSON list to stdout.
pub fn print_list_json(entries: &[ListEntry]) -> Result<()> {
    println!("{}", serde_json::to_string(entries)?);
    Ok(())
}

/// Format the first line of an error for stderr reporting.
pub fn err_first_line(err: &anyhow::Error) -> String {
    first_line(&format!("{err:#}")).to_string()
}
