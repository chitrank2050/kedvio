# Telemetry planning evidence

Reviewed 2026-10-20. This records source/planning evidence; the [qualification probe](../../evaluations/transcript-ingestion/qualification.md) has now run on invented inputs. No live transcript compatibility test has run. No private session file was read.

## Provider findings

| Candidate | Verified source fact | Limit / decision |
| --- | --- | --- |
| Claude Code JSONL | [Official session docs](https://code.claude.com/docs/en/sessions) describe JSONL storage and explicitly call its entry format internal and changeable between versions. [Usage documentation](https://platform.claude.com/docs/en/build-with-claude/prompt-caching) defines API counters, not a pinned transcript envelope. | Invented envelopes remain candidates. Require exact version/provenance before production adoption; approved sanitized capture/export is a gate, not blanket authorization to inspect sessions. |
| Codex native record | Public tag `rust-v0.160.0` resolves through annotated tag `79b1b666f2e8551f8abbbca34957227f67f3f553` to commit `a956835d020762cb2b570053af06f643a11c0ecc`. [TokenUsageRecord](https://github.com/openai/codex/blob/a956835d020762cb2b570053af06f643a11c0ecc/codex-rs/protocol/src/protocol.rs#L2264) holds response identity, native usage and cumulative summaries. [History](https://github.com/openai/codex/blob/a956835d020762cb2b570053af06f643a11c0ecc/codex-rs/history/src/lib.rs#L201) and its [wire enum](https://github.com/openai/codex/blob/a956835d020762cb2b570053af06f643a11c0ecc/codex-rs/history/src/rollout_payload.rs#L54) permit `type=token_usage_record` with `payload`; outer timestamp/ordinal are flattened by RolloutLine. | Prefer investigating native `payload.usage` and unique response identity before cumulative arithmetic. Representability does not prove writer emission, completeness or the installed client's live files; those remain qualification/acceptance gates. Never also sum its turn/thread summaries. |
| Codex cumulative record | [Pinned TokenUsageInfo](https://github.com/openai/codex/blob/a956835d020762cb2b570053af06f643a11c0ecc/codex-rs/protocol/src/protocol.rs#L2276) has total/last counters. [TokenUsage](https://github.com/openai/codex/blob/a956835d020762cb2b570053af06f643a11c0ecc/codex-rs/protocol/src/protocol.rs#L2241) defaults missing cache-write counts to zero; total counters can be display-adjusted. | Preserve raw field presence, compare monotonic deltas only with a justified baseline, and never automatically combine/fallback between native and cumulative profiles. The old cumulative candidate is research input, not the preferred source by assumption. |

## Current repository seams

- `src/metrics.rs` is the existing aggregate ledger; a future transcript store belongs in child modules rather than a speculative rewrite of it.
- `src/core/paths.rs` already resolves platform state and `KEDVIO_ROOT`. The future store must reuse it.
- `src/commands/metrics.rs::manage_with_interactive` currently routes ordinary reset into RTK cleanup when available. A future transcript-only action must return through its own path, preserving ordinary metrics/RTK/source logs. This planning work does not modify existing reset behavior.
- `src/cli.rs` owns both the Savings command definition and its dispatch. Future cache wiring must branch before watch/RTK/compression paths and preserve existing CLI semantics; do not assume dispatch is in main.rs.
- The old candidate corpus on `codex/v0.4-contracts` is invented and lacks live-envelope qualification. Reuse reviewed ideas, not its evidence labels or expected totals without checking the pinned source.

## Why the first unit is a qualification probe

Freezing a complete ingestion design now would assume provider layouts and reader limits that the approved contract requires us to measure. One standalone probe can reject those assumptions without introducing private collection, consent migrations or a second persistent ledger. It adds no product dependency and yields an independently reviewable result before storage/CLI design.

The next plan must still solve transactional checkpoints/deduplication, discovery fairness, private operational metadata and source replacement. None is proved by in-memory arithmetic or frame tests. Production support remains blocked by its own evidence and human review; qualification is not a substitute for that work.
