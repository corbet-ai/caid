#!/usr/bin/env bash
# Verify the datasets in the tree, their kinds against the vocabulary of the
# pinned caip: the file is read from the checkout cargo already has, not copied.
set -euo pipefail
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
manifest=$(cargo metadata --locked --format-version 1 |
  grep -oE '"manifest_path":"[^"]*/caip-[^"]*/Cargo\.toml"' | cut -d'"' -f4)
exec cargo run --locked -q -- check --root datasets --kinds "${manifest%/Cargo.toml}/data/kinds.toml"
