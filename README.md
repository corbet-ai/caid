# caid

<!-- ccid:security:begin (rendered by ccid render; do not edit by hand) -->
**Security and dependencies:** watched by Renovate (with OSV vulnerability alerts); an update is merged only when its tests pass. See the [security policy](SECURITY.md).
<!-- ccid:security:end -->

Datasets for the cai family: declared dataset manifests, content checks and pointers. This repository is the letter `d` (Datasets) of family `cai` in `corbet-ai`; tools ask for a bucket (kind and tier), never a model. This repository declares datasets (manifests with content digests and pointers) so benchmark and learning pieces can reference data by digest instead of by path.

## Dataset manifest

A dataset is a directory containing `dataset.toml` plus payload files. The `id` must equal the directory name. Fields:

| field | required | meaning |
|---|---|---|
| `id` | yes | lowercase `[a-z0-9_-]+`; must equal the directory name |
| `title` | no (default `""`) | human-readable title |
| `kind` | yes | bucket kind served: an id of [`caip`](https://git.corbet.ch/corbet-ai/caip)'s kind vocabulary, e.g. `closed-set-decision` (checked only with `--kinds`) |
| `license` | yes | SPDX-style licence identifier |
| `private` | yes | true = not for publication |
| `source` | yes | name or `https://` URL the data came from |
| `files` | yes, ≥1 | `[[files]]` entries: `path`, `sha256`, `bytes` |

Each `[[files]]` entry gives a relative `path` (no absolute path, no `..`, no backslash), a `sha256` of exactly 64 lowercase hex characters, and a non-negative `bytes` size. Digests are SHA-256 hex; verification is offline — the library streams each payload file, checks its size first, then its digest, and reports `missing`/`size`/`digest` mismatches. Unknown fields are rejected.

## Commands

Global: `caid [--root DIR] <command>`. `--root` defaults to `datasets` (relative to the current directory). A dataset directory is any immediate subdirectory of the root containing a `dataset.toml`.

### `caid check [--root DIR] [--dataset ID] [--kinds FILE] [--json]`

Verifies dataset manifests and payload digests.

- Without `--dataset`: verifies every dataset directory under the root, in directory-name order. A subdirectory without `dataset.toml` is skipped silently. A subdirectory with `dataset.toml` that fails to parse counts as a failure for that dataset (problem `manifest`, path `dataset.toml`).
- With `--dataset ID`: verifies only `<root>/<ID>`; if that directory has no `dataset.toml`, exits 2 with stderr `caid: dataset <ID>: no dataset.toml`.
- With `--kinds FILE` (`caip`'s `kinds.toml`, read and validated by `caip`): a dataset whose `kind` is no id of the vocabulary is a problem (`kind`, path `dataset.toml`). A missing or invalid vocabulary exits 2.
- Human output, one line per dataset: `ok <id> (<n> files)` or `FAIL <id>: <path> <problem>` (one line per mismatch). Final line: `checked <k> datasets, <m> problems`.
- `--json` output: `{"datasets":[{"id":"...","ok":true,"files":3,"problems":[]}, ...],"checked":k,"problems":m}` where each problem is `{"path":"...","problem":"missing|size|digest|manifest|kind"}` (manifest and kind problems use path `dataset.toml`).
- Exit codes: `0` = all datasets ok; `1` = at least one problem (mismatch or manifest error); `2` = usage/IO error (root missing, unreadable root, dataset not found). Diagnostics for exit 2 go to stderr prefixed `caid: `.

### `caid list [--root DIR] [--kind K] [--private|--no-private] [--json]`

Lists datasets declared under the root without verifying payload content.

- Parses every manifest under the root. Parse failures print `caid: <dirname>: <error first line>` to stderr and are counted; they do not appear in the list. `--kind` filters by exact kind match. `--private` / `--no-private` filter by privacy.
- Human output, one line per dataset, sorted by id: `<id>\t<kind>\t<files>\t<total-bytes>\t<private|public>\t<title-or-empty>`. `total-bytes` is the sum of declared manifest `bytes` (unverified).
- `--json` output: `[{"id":...,"kind":...,"title":...,"private":bool,"files":n,"bytes":sum,"source":...}]` in id order.
- Exit codes: `0` normally (including zero matches); `2` on root IO error. Parse failures do not change the exit code but are counted on stderr as `caid: skipped <k> unparseable manifests` when k>0.

### Seed dataset

`triage-titles-20` (kind `closed-set-decision`, `private = true`) is declared, verified in-tree and never part of a release artifact. Its origin is `cai-b-cases`. Verify it with `caid check --root datasets`.

## Checks and releases

The crate is at the repository root. Its tests and lints, with the lock as committed, plus the dataset check and the gate:

    cargo test --locked
    cargo clippy --locked --all-targets -- -D warnings
    cargo fmt --all -- --check
    cargo run --locked -q -- check --root datasets
    runner-suite <clone> <commit>

`.ci/ccid.toml` declares these checks; the generated files (`.ci/jobs.json`, `.forgejo/workflows/*`) are rendered with `ccid render` and never edited by hand.

## Releases

`caid` has a release. It is built only when a release is dispatched (`cidr` via `.ci/release.toml`), never on a commit: one static x86_64 Linux binary for `linux-x86_64`, named `caid-v<version>-x86_64-unknown-linux-musl`. Promotion adds `SHA256SUMS`. A release is tagged `caid-v<version>`, the version being the one in `Cargo.toml`. See `.ci/release.toml` and `.ci/caid-release-build.sh`.

`datasets/` is repository content verified in-tree by CI (the `caid-datasets` check) and is NOT part of any release artifact; the private seed dataset `triage-titles-20` never leaves this repository.

The consumer is `corbet-nix/nixai` (the ai family's deployer; settings in `infra/configs/ai.nix`), which takes the published binary by version + checksum and never compiles `caid`.

## Licences

`caid` is LGPL-3.0-only with the LGPL-3.0 linking exception (`LICENSE`, `LICENSE.md`, `LICENSES/`).
