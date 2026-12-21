// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! caid: datasets for the cai family.
//!
//! This crate declares datasets (manifests with content digests and
//! pointers) so benchmark and learning pieces can reference data by
//! digest instead of by path. Tools ask for a bucket (kind and tier),
//! never a model.
//! The [`manifest`] module parses `dataset.toml` strictly and verifies
//! payload digests offline.

pub mod cli;
pub mod manifest;

/// The name of this crate.
pub const CRATE_NAME: &str = "caid";
