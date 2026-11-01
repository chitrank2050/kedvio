# Isolated pack evaluation probes

Research tooling only. This crate is outside the production workspace, has its own Cargo.lock, and does not add Kedvio CLI flags or default runtime dependencies. Never use these probes to transform real workspaces. The 70 input files are public synthetic fixtures.

## Reproduce

```sh
cargo build --manifest-path tools/pack-evaluation/Cargo.toml --release --locked --all-features
python3 -m venv /private/tmp/kedvio-pack-eval-venv
/private/tmp/kedvio-pack-eval-venv/bin/pip install -r tools/pack-evaluation/requirements.txt
/private/tmp/kedvio-pack-eval-venv/bin/python tools/pack-evaluation/run.py \
  --binary tools/pack-evaluation/target/release/kedvio-pack-evaluation \
  --tokens --output /private/tmp/pack-evaluation-results.json
python3 -m unittest discover -s tools/pack-evaluation -p 'test_*.py'
```

The tokenizer may download public encoding tables into its normal temporary cache; no fixture is sent to an API. There is no agent/model inference in this trial. Root-shape, numeric-spelling and duplicate-member comparisons use an independent Python parser. The source-only conservative subset excludes floating numeric forms, oversized integers, duplicate keys, containers/nested data and inconsistent row/member order before considering codec results. It is an evaluation classifier, not a production codec.

The TOON dependency enables serde_json's preserve_order/float_roundtrip features in this isolated crate. Its hook-encoder observations therefore are not byte-for-byte production hook benchmarks. The root-array/container collision is independent of key ordering. Production pack measurements use the separately built unmodified root binary.

Optional resource measurements (macOS RSS collection requires `/usr/bin/time -l` access):

```sh
cargo build --release --locked
python3 tools/pack-evaluation/measure.py
```

This rebuilds five probe feature combinations and restores the all-features probe last. It writes `resources.json` in the evaluation report directory. Probe binary/RSS deltas are not integrated production CLI costs. Time samples exclude startup for the tiny parser probes; production pack timing includes subprocess startup. No cold-cache performance, multi-platform release qualification, official TOON conformance suite, nested/signature goldens or agent interpretation benchmark is claimed.

Verification includes both root quality gates and `cargo clippy --manifest-path tools/pack-evaluation/Cargo.toml --locked --all-features -- -D warnings`. Candidate compatibility was additionally checked with Rust 1.88; lockfile checksums pin crates. No new parser or codec is adopted by retaining this tooling.

## Dependency checks

This separate workspace needs its own locked build and advisory check; the root lockfile audit does not cover it. CI includes its paths and all optional feature dependencies. Repeat locally with:

```sh
cargo deny --manifest-path tools/pack-evaluation/Cargo.toml --all-features --locked check advisories
cargo test --manifest-path tools/pack-evaluation/Cargo.toml --all-features --locked
```

The evaluation lockfile includes the current Kedvio path dependency graph. Its targeted advisory patches are Tokio 1.54.1 ([timer race](https://rustsec.org/advisories/RUSTSEC-2026-0384.html)), ctutils 0.4.4 ([constant-time operations](https://rustsec.org/advisories/RUSTSEC-2026-0385.html)) and rustls-webpki 0.103.16 ([intermediate certificate distrust](https://rustsec.org/advisories/RUSTSEC-2026-0382.html)). These evaluation updates do not modify the production lockfile or adopt TOON/AST compaction.
