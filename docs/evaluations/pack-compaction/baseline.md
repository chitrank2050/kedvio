# Pack evaluation baseline

Historical experiment: reproduce the archived probe from Git revision `6e165d0`. The current CLI/release pipeline does not depend on that research crate; recorded results retain their original scope.

Source baseline: `ad6c5e4`, measured on 2026-10-20. Production source, root Cargo.toml and root Cargo.lock are unchanged by this evaluation. Platform: `macOS-27.0.1-arm64-arm-64bit`; compiler: `rustc 1.93.1 (01f6ddf75 2026-02-11)`. Candidate all-features checks also passed with installed Rust 1.88.0 on this Apple Silicon machine. Other target builds are not qualified.

## Controls and reproducibility

The synthetic manifest contains 40 Rust source files and 30 JSON cases, with original authored expectations/provenance and SHA-256 values. Manifest SHA-256: `379645f91e959b882e008f0f8975d02c4b6b19f2839cab8baae7d3fe32b20f21`. The development/held-out split was assigned before running the probes, but the evaluator authored and inspected the cases; it is not a blind benchmark. Parser goldens check whole-file top-level spans and explicit malformed-file fallback, not signatures or nested declaration precision/recall.

Candidate versions: Syn 3.0.6 (MIT/Apache-2.0), Tree-sitter 0.25.10 + Rust grammar 0.24.2 (MIT), toon-format 0.7.0 without CLI defaults (MIT). Exact transitive versions/checksums are in the isolated `tools/pack-evaluation/Cargo.lock`. The TOON package targets spec 4.4; a pinned upstream conformance suite was **not** run. Latest Tree-sitter 0.27.1 was excluded because it requires Rust 1.90. Candidate compatibility is checked, not inferred from a missing MSRV field.

Tokenizers: tiktoken 0.12.0, encodings cl100k_base and o200k_base; other Python package versions are recorded in tokenizer-environment.txt. Public encoding tables were downloaded; no input was sent to a model/service. The small single-file envelope proxy includes the complete XML/Markdown/JSON document, explicit content-format metadata, original path and decoding instructions. Metadata and subset classifier were refined during exploratory probing; this is not a preregistered confirmatory experiment.

The proposed pack-cost limits were recorded before measuring: added p95 <= max(20%, 25 ms), added peak RSS <= max(25%, 8 MiB), added stripped binary <= 2 MiB. They are **not certified** by standalone parser/codec probes: integration into pack was intentionally not built. Cold-cache behavior and agent reconstruction are unmeasured.

## Production release-build pack control

Command: `target/release/kedvio pack tests/fixtures/pack-evaluation --format json`.

- Stripped executable: 5,156,832 bytes.
- Bundle: 72 records, 51,995 bytes, 12,999 estimated tokens (UTF-8 bytes/4).
- Bundle SHA-256: `64683d06c19ad755d796a9726faac1ff1315ce1272e584379ccfa524242dcefb`.
- Thirty measured subprocess runs after five warmups: median 13.324 ms, nearest-rank p95 14.331 ms. Includes process startup and warm filesystem caches.

The 72 records include the 70 fixtures, manifest and corpus README. This is a small synthetic workspace, not a representative large repository performance claim. Raw data: [resources.json](resources.json), [results.json](results.json). Reproduce with tooling instructions at `git show 6e165d0:tools/pack-evaluation/README.md`.
