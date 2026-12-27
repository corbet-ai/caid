// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! caid: datasets for the cai family.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use caid::cli::{self, ListLoad};

/// Datasets for the cai family: declared dataset manifests, content checks and pointers
#[derive(Parser)]
#[command(
    name = "caid",
    version,
    about = "Datasets for the cai family: declared dataset manifests, content checks and pointers"
)]
struct Cli {
    /// Root directory containing dataset subdirectories.
    #[arg(long, global = true, default_value = "datasets")]
    root: PathBuf,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Verify dataset manifests and payload digests.
    Check {
        /// Verify only this dataset id (a subdirectory of --root).
        #[arg(long)]
        dataset: Option<String>,
        /// `caip`'s kind vocabulary (kinds.toml): each dataset's kind must be one of its ids.
        #[arg(long)]
        kinds: Option<PathBuf>,
        /// Emit JSON instead of human-readable lines.
        #[arg(long)]
        json: bool,
    },
    /// List datasets declared under the root.
    List {
        /// Show only datasets of this kind.
        #[arg(long)]
        kind: Option<String>,
        /// Show only private datasets.
        #[arg(long)]
        private: bool,
        /// Show only public datasets.
        #[arg(long)]
        no_private: bool,
        /// Emit JSON instead of human-readable lines.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("caid: {}", cli::err_first_line(&err));
            ExitCode::from(2)
        }
    }
}

fn run(cli: Cli) -> anyhow::Result<ExitCode> {
    match cli.command {
        Commands::Check {
            dataset,
            kinds,
            json,
        } => run_check(&cli.root, dataset.as_deref(), kinds.as_deref(), json),
        Commands::List {
            kind,
            private,
            no_private,
            json,
        } => {
            if private && no_private {
                eprintln!("caid: --private and --no-private cannot both be set");
                return Ok(ExitCode::from(2));
            }
            let private_filter = if private {
                Some(true)
            } else if no_private {
                Some(false)
            } else {
                None
            };
            run_list(&cli.root, kind.as_deref(), private_filter, json)
        }
    }
}

fn run_check(
    root: &std::path::Path,
    dataset: Option<&str>,
    kinds: Option<&std::path::Path>,
    json: bool,
) -> anyhow::Result<ExitCode> {
    let kinds = kinds.map(caip::load_kinds_vocab).transpose()?;
    let dirs = if let Some(id) = dataset {
        if !caid::manifest::valid_id(id) {
            eprintln!("caid: invalid dataset id {id}");
            return Ok(ExitCode::from(2));
        }
        let dir = root.join(id);
        let is_real_dir = std::fs::symlink_metadata(&dir).is_ok_and(|m| m.file_type().is_dir());
        let is_real_manifest = std::fs::symlink_metadata(dir.join("dataset.toml"))
            .is_ok_and(|m| m.file_type().is_file());
        if !is_real_dir || !is_real_manifest {
            eprintln!("caid: dataset {id}: no dataset.toml");
            return Ok(ExitCode::from(2));
        }
        vec![dir]
    } else {
        cli::discover(root)?
    };

    let outcomes: Vec<_> = dirs
        .iter()
        .map(|dir| cli::check_one(dir, kinds.as_deref()))
        .collect();
    let report = cli::build_report(outcomes);

    if json {
        cli::print_check_json(&report)?;
    } else {
        cli::print_check_human(&report.datasets);
    }

    if report.problems > 0 {
        Ok(ExitCode::from(1))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn run_list(
    root: &std::path::Path,
    kind: Option<&str>,
    private_filter: Option<bool>,
    json: bool,
) -> anyhow::Result<ExitCode> {
    let dirs = cli::discover(root)?;

    let mut entries = Vec::new();
    let mut skipped: usize = 0;
    for dir in &dirs {
        match cli::list_one(dir) {
            ListLoad::Entry(entry) => {
                if let Some(kind_filter) = kind
                    && entry.kind != kind_filter
                {
                    continue;
                }
                if let Some(private_want) = private_filter
                    && entry.private != private_want
                {
                    continue;
                }
                entries.push(entry);
            }
            ListLoad::Unparseable { dirname, error } => {
                eprintln!("caid: {dirname}: {error}");
                skipped += 1;
            }
        }
    }

    entries.sort_by(|a, b| a.id.cmp(&b.id));

    if json {
        cli::print_list_json(&entries)?;
    } else {
        cli::print_list_human(&entries);
    }
    if skipped > 0 {
        eprintln!("caid: skipped {skipped} unparseable manifests");
    }

    Ok(ExitCode::SUCCESS)
}
