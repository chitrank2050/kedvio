# Invented transcript candidates

All IDs, timestamps, counters and content in this directory are invented. No private logs were read or copied. These fixtures qualify arithmetic and candidate extraction, not live-client compatibility.

- `claude-candidate.jsonl`: invented assistant/message envelope with [Claude API cache categories](https://platform.claude.com/docs/en/build-with-claude/prompt-caching). [Claude Code](https://code.claude.com/docs/en/sessions) calls its raw JSONL format internal and changeable. No versioned transcript-envelope claim is made.
- `codex-native-candidate.jsonl`: shape based on public tag `rust-v0.160.0`, annotated tag `79b1b666f2e8551f8abbbca34957227f67f3f553`, commit `a956835d020762cb2b570053af06f643a11c0ecc`: [TokenUsageRecord and counters](https://github.com/openai/codex/blob/a956835d020762cb2b570053af06f643a11c0ecc/codex-rs/protocol/src/protocol.rs#L2241), [history](https://github.com/openai/codex/blob/a956835d020762cb2b570053af06f643a11c0ecc/codex-rs/history/src/lib.rs#L201), [payload serialization](https://github.com/openai/codex/blob/a956835d020762cb2b570053af06f643a11c0ecc/codex-rs/history/src/rollout_payload.rs#L54). Only native `payload.usage` contributes. Other counters are intentionally different to catch double counting.
- `codex-cumulative-candidate.jsonl`: invented event envelope with pinned total counters, for comparison only. Missing cache-write fields stay unknown despite upstream serde defaults. `info:null` represents no usage update; reasoning is part of output, not added again.

Native persisted-wire representability is supported by the source; actual writer emission, completeness and installed-client compatibility remain unverified. The cumulative baseline in tests is explicitly hypothetical, never inferred from arbitrary first observations. Source discovery, persistent identity handling and production ingestion require separate evidence.

For historical reproduction, check out Git revision `6e165d0` and run the isolated probe tests with `cargo test --manifest-path tools/transcript-evaluation/Cargo.toml --locked`. Product Cargo files and dependencies are unchanged.

See the [qualification decision](../../../docs/evaluations/transcript-ingestion/qualification.md) for measured outcomes and the remaining adoption gates.
