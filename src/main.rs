// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! caid: datasets for the cai family.

use clap::Parser;

/// Datasets for the cai family: declared dataset manifests, content checks and pointers
#[derive(Parser)]
#[command(
    name = "caid",
    version,
    about = "Datasets for the cai family: declared dataset manifests, content checks and pointers"
)]
struct Cli {}

fn main() {
    let _cli = Cli::parse();
}
