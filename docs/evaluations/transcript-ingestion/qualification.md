# Transcript qualification decision

Evaluated 2026-10-20; reviewed correction and refreshed measurements 2026-10-21 against the [approved qualification plan](../../plans/v0.4/telemetry-qualification.md) and [pinned source findings](../../plans/v0.4/telemetry-evidence.md). This is an isolated experiment, not a Kedvio runtime feature. All inputs are invented or generated; no private logs, existing metrics or client configurations were read or changed.

## Decision

| Schema                                       | Qualification result                                                                                                                                             | Adoption decision                                                                                                                                                                                            |
| -------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Claude API-shaped candidate                  | **Needs evidence.** Synthetic arithmetic, duplicate/conflict handling, unknown counters and extraction pass.                                                     | Do not adopt a production transcript adapter. Its invented envelope has no pinned Claude Code version/export provenance. Official docs call raw JSONL internal and changeable.                               |
| Claude Code 2.1.285 captured runtime profile | **Locally qualified** separately from the invented candidate: installed-client capture repeats final message usage across two text blocks.                       | Adopt only the pinned final-assistant profile with message-ID deduplication; broader workflows, versions and real-provider billing remain unverified.                                                        |
| Codex native `a956835`                       | **Qualified candidate** for the pinned representable wire shape and tested arithmetic. Only `payload.usage` contributes; response identities deduplicate copies. | Prefer further native-source investigation. Pinned writer-path inspection is now recorded in the source findings. Coverage is best-effort; installed-client acceptance and production adoption remain gated. |
| Codex cumulative `a956835`                   | **Needs evidence.** Checked delta comparisons pass for explicitly justified synthetic baselines; unknown origins and regressions remain uncertain.               | Keep as a separate comparison, not an automatic fallback. Display counters and baseline inheritance require evidence; never combine them with native observations.                                           |

No production reader limits are adopted. The probe establishes bounded behavior on deliberately constructed inputs, not representative client size distributions. Keep the experimental limits below for reproducible evaluation; the production plan must review them against qualified versioned envelope evidence first. No additional private-data access is authorized by this decision.

## What the probe establishes

- Claude `100 + 60 + 20` produces 180 total input. Codex 150 input with 80 reads remains 150. Reasoning is not added again to output.
- Identical identities count once. Conflicting identities lose all credit, including the first observation. Missing/oversized identities, malformed records and framing gaps remain visible as incomplete coverage while supported counts survive.
- Missing optional cache counters remain null; known zero stays zero. Mixed covered denominators exclude observations lacking input/read evidence. No accepted observation means unavailable counts, not fabricated zero.
- Cumulative totals `100, 100, 150` contribute 150 under an explicitly hypothetical original-start baseline. Unknown origins and decreasing/contradictory deltas contribute no guessed history.
- LF/CRLF limits include delimiters. Partial tails leave the last complete-line offset unchanged. Oversized discard can resume across five 2 MiB invocations without parsing a suffix as a new record; it counts once at LF and eventually reaches the next valid line.
- Physical reads, including buffer prefetch, stay within their invocation budget because Take wraps the underlying Read before BufReader. Completed-line limits count malformed and ignored records too.
- Duplicate JSON keys, invalid UTF-8, negative/overflow/contradictory counters and nesting beyond 128 containers reject with controlled errors. The independent depth check covers ignored fields and escaped strings before parsing.
- CLI accepts only `--scenario all --json`. An arbitrary input-path attempt fails before work, emits only a controlled error and leaves the sentinel file intact. Candidate events are neither Debug nor Serialize; success/error reports contain no tested content/identity sentinels.

These tests do not establish durable identities, on-disk privacy, complete history, live billing, parallel writers, fair discovery, source replacement or crash recovery. No cache dollars, subscription savings or savings caused by Kedvio are inferred.

## Experimental parameters and measurements

Standalone Rust 2024 workspace, MSRV 1.88; exact serde 1.0.229 and serde_json 1.0.151, with its own committed Cargo.lock. The probe enables serde_json's `unbounded_depth` feature solely to replace its default recursion guard with an independently enforced 128-container limit, including ignored subtrees. No product Cargo file changed.

| Parameter          | Experimental value                | Evidence / limitation                                                                                                          |
| ------------------ | --------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| Input buffer       | 64 KiB                            | Underlying physical reader is capped before buffering.                                                                         |
| Retained line      | 1 MiB including LF                | Cap minus one/equal/plus one tested with valid JSON and LF/CRLF; larger records discarded.                                     |
| Read work          | 10 MiB per invocation             | Includes prefetch; discard-continuation test uses 2 MiB per call.                                                              |
| Completed lines    | 1,000 per invocation              | Ignored/malformed lines consume budget; budget termination conservatively marks incomplete, even if a later call may find EOF. |
| JSON nesting       | 128 containers                    | 127/128 accepted; 129 rejected, including ignored fields.                                                                      |
| Transient identity | 256 decoded UTF-8 bytes, nonempty | Escaped equivalent IDs deduplicate; unsupported IDs do not contribute.                                                         |

Release run: rustc 1.93.1 (`01f6ddf75`), arm64 macOS 27.0.1. Rust 1.88.0 (`6b00bc388`) check also passes. `/usr/bin/time -l` reported maximum RSS **3,407,872 bytes** for the whole ten-scenario process, including the runtime/allocator. This is one local run, not incremental overhead, a speed guarantee or a real-client workload estimate. Stress input is streamed, not allocated as one giant fixture. Depth and full-size validity boundary tests run separately from this RSS measurement.

[Measurement JSON](measurements.json) records the exact run. Total synthetic sizes are 207, 496, 236, 6,696, 124,496, 286, 495, 8,389,105, 505 and 565 bytes respectively in the table's order. The many-small scenario stops with backlog before reading its final valid usage record.

| Scenario         | Physical bytes | Framed bytes | Complete lines | Peak retained capacity (bytes) | Elapsed (ns) |
| ---------------- | -------------: | -----------: | -------------: | -----------------------------: | -----------: |
| claude           |            207 |          207 |              1 |                            207 |        70625 |
| codex_native     |            496 |          496 |              1 |                            496 |        20250 |
| codex_cumulative |            236 |          236 |              1 |                            236 |         8833 |
| ignored          |           6696 |         6696 |            101 |                            496 |       125834 |
| many_small       |          65536 |        62000 |           1000 |                             62 |      1095459 |
| deep             |            286 |          286 |              1 |                            286 |        66583 |
| partial          |            495 |          495 |              0 |                            495 |         1500 |
| large            |        8389105 |      8389105 |              2 |                        1048576 |      4014625 |
| malformed        |            505 |          505 |              2 |                            496 |        23500 |
| unsupported      |            565 |          565 |              2 |                            496 |         7542 |

Physical prefetch can exceed bytes consumed by framing, as the many-small row demonstrates; both remain within the byte cap. Partial/budget tails must be reopened from the committed offset with a fresh buffer, so rereads can cost additional bounded work. Synthetic discard tests simulate that protocol; no persistent checkpoint implementation exists.

## Reproduce and verify

```sh
cargo fmt --manifest-path tools/transcript-evaluation/Cargo.toml --check
cargo clippy --manifest-path tools/transcript-evaluation/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path tools/transcript-evaluation/Cargo.toml --locked
cargo +1.88.0 check --manifest-path tools/transcript-evaluation/Cargo.toml --locked
cargo doc --manifest-path tools/transcript-evaluation/Cargo.toml --no-deps --locked
cargo build --release --manifest-path tools/transcript-evaluation/Cargo.toml --locked
/usr/bin/time -l tools/transcript-evaluation/target/release/kedvio-transcript-evaluation --scenario all --json
```

18 probe tests pass on both toolchains. Initial missing-implementation failures were observed at the accounting, framing and CLI seams; signed-counter range, exact depth and mixed-input coverage tests also failed before their fixes. Root fmt, warnings-denied Clippy, tests (482 passed, 2 ignored) and rustdoc pass. Existing loopback fixtures and macOS resource measurement require permissions unavailable in the default sandbox; both were rerun successfully with those permissions. Hosted checks are reported separately by the PR, not inferred from local results.

## Independent review and correction

The whole-probe review found one important issue: deserializing a shared typed envelope before its discriminator made benign progress fields look like invalid usage. The regression test failed before correction. Extraction now validates the whole JSON document first, then routes by outer/nested discriminator and deserializes only the selected profile's fields. Progress scenarios contain colliding field names as a CLI integration check. All 18 tests pass after the fix, including on Rust 1.88; no Critical or Minor findings were reported. Live compatibility, persistent state and generalized performance remain outside this experiment's evidence.

## Runtime and local acceptance follow-up

Review this qualification and its code before accepting a production ingestion design. The [writer-path follow-up](../../plans/v0.4/telemetry-evidence.md#pinned-codex-writer-path-follow-up) establishes native Codex emission intent and an upstream regression test, with explicit best-effort coverage limits. The [runtime slice](../../content/reference/transcripts.md) supplies opt-in controls, bounded scans and private transactional counts for Codex 0.160.0 and Claude Code 2.1.285. [Installed-client acceptance](../../plans/v0.4/telemetry-evidence.md#installed-client-acceptance-on-this-mac-2026-10-22) passed against a synthetic loopback backend on this Mac, using fresh sessions only. Real-provider cache behavior/billing and broader client workflows/versions remain unverified. The earlier invented Claude candidate remains a separate historical probe; adoption uses the new versioned captured profile.

The runtime implementation and tests now cover private transactional state, source fairness, copied-source deduplication, atomic counters/checkpoints, identity-key recovery errors, capacity exhaustion, consent history choices, counts/coverage JSON and transcript-only reset bypassing existing RTK reset behavior. Its supported source mode and numerical limits are documented explicitly; these remain bounded implementation choices rather than measured live-client completeness. Unknown schemas remain unsupported. Reporting/pricing, dashboard and MCP stay separate. No runtime feature, version bump or release is produced by this evaluation.
