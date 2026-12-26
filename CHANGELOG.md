# Changelog

## Unreleased

- Initial crate scaffold with CI and release declarations; no dataset capability yet.
- Dataset manifest type with strict parsing and SHA-256 verification (library; CLI follows).
- `caid check` and `caid list` commands for verifying and listing declared datasets.
- Seed dataset `triage-titles-20` (invented titles, kind `decide`) verified by a new `caid-datasets` CI check.
- Release build verified end-to-end (deterministic static artifact); documentation completed.
- `caid check --kinds` checks each dataset's kind against `caip`'s vocabulary; the seed dataset's kind is `closed-set-decision`.
