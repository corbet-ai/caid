# caid

<!-- ccid:security:begin (rendered by ccid render; do not edit by hand) -->
**Security and dependencies:** watched by Renovate (with OSV vulnerability alerts); an update is merged only when its tests pass. See the [security policy](SECURITY.md).
<!-- ccid:security:end -->

Datasets for the cai family: declared dataset manifests, content checks and pointers. This repository is the letter `d` (Datasets) of family `cai` in `corbet-ai`; tools ask for a bucket (kind and tier), never a model. This repository declares datasets (manifests with content digests and pointers) so benchmark and learning pieces can reference data by digest instead of by path.

## Build and checks

The crate is at the repository root. Its tests and lints, with the lock as committed:

    cargo test --locked
    cargo clippy --locked --all-targets -- -D warnings
    cargo fmt --all -- --check

`.ci/ccid.toml` declares these checks; the generated files (`.ci/jobs.json`, `.forgejo/workflows/*`) are rendered with `ccid render` and never edited by hand.

## Releases

`caid` has a release. It is built when it is dispatched, never on a commit: one static x86_64 Linux binary (`caid-v<version>-x86_64-unknown-linux-musl`), plus `SHA256SUMS` added by promotion. A release is tagged `caid-v<version>`, the version being the one in `Cargo.toml`. See `.ci/release.toml` and `.ci/caid-release-build.sh`.

## Licences

`caid` is LGPL-3.0-only with the LGPL-3.0 linking exception (`LICENSE`, `LICENSE.md`, `LICENSES/`).
