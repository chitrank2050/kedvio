# Prompt-cache telemetry qualification implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use `executing-plans` for inline execution after human plan approval, or an explicitly selected subagent workflow. Steps use checkboxes. This plan implements the qualification prerequisite, not production ingestion.

**Goal:** Qualify provider accounting and bounded JSONL reading with public-source evidence and invented fixtures before designing state/CLI wiring.

**Architecture:** Build one isolated Rust probe with embedded synthetic inputs, pure accounting functions and a bounded reader. It has no default source directories, arbitrary input-path option, transcript discovery, persistent state or network calls. Publish pass/fail evidence; promote neither code nor schema claims into Kedvio automatically.

**Tech Stack:** Rust 1.88/edition 2024; standalone `[workspace]` at `tools/transcript-evaluation`; exact `serde = 1.0.229` (derive) and `serde_json = 1.0.151`, matching the current root lockfile; a separately committed probe lockfile. Product Cargo files stay unchanged.

**Spec:** [Approved v0.4 contract](contracts.md), especially accounting, bounded ingestion and evidence gates; [current source findings](telemetry-evidence.md). PR #14 approved the contract, not its future runtime guarantees.

## Global constraints

- Transcript ingestion is separately opt-in; ordinary metrics consent, MCP setup and tool calls do not enable it.
- Tests use invented fixtures or explicitly approved sanitized exports; never implicitly inspect private session directories.
- Counts work without pricing. Preserve unknown values separately from known zero; do not combine provider estimates with compression savings.
- Original paths/IDs, messages and credentials must not enter aggregate exports or diagnostics. Probe reports contain controlled scenario/schema labels, counts, limits and measurements only.
- Source logs, existing metrics, client configs, product dependencies, MSRV, versions, CHANGELOG.md and public-distribution policy remain unchanged.
- No production adoption before a reviewed qualification decision. Dashboard, pricing, storage, consent CLI and MCP are later implementation units.

## Review focus

1. Native usage and cumulative counters present together must never double-count a completion (Task 1).
2. A missing upstream field with a serde default must remain unknown in our extraction, rather than acquire an invented zero (Task 1).
3. Copied/duplicate identities with conflicting usage must not leave the first observation silently credited (Task 1).
4. An oversized record spanning invocations must not have its suffix parsed as a fresh JSON record; partial tails must remain uncommitted (Task 2).
5. Arbitrary content, malformed-line excerpts and source identifiers must not leak through success/error JSON or diagnostics (Tasks 1–3).

## Files and shared interfaces

Create `tools/transcript-evaluation/{Cargo.toml,Cargo.lock,src/lib.rs,src/accounting.rs,src/reader.rs,src/main.rs,tests/qualification.rs}`. Keep accounting, framing and measurement entry points separate; do not restructure `src/metrics.rs`.

Create `tests/fixtures/transcripts/{README.md,claude-candidate.jsonl,codex-native-candidate.jsonl,codex-cumulative-candidate.jsonl}`. Generate malformed, large/deep, partial-tail and replay variations inside the Rust tests; no large checked-in corpus or independent arithmetic-only manifest harness.

Create `docs/evaluations/transcript-ingestion/qualification.md` for the execution results and decision. The current planning PR creates none of the probe/fixture files above.

## Task 1: Qualify pinned envelopes and pure accounting

**Files:** fixture README/three JSONL files; probe Cargo files, `src/lib.rs`, `src/accounting.rs`, `tests/qualification.rs`.

Fixtures are compile-time `include_bytes!` inputs selected by a closed `Scenario` enum. Candidate schema labels are `claude_candidate`, `codex_native_a956835`, `codex_cumulative_a956835`; none is a live-support claim. Fold crate setup, fixture provenance and selective extraction into this independently testable accounting unit.

**Interfaces:** define `UsageCounts { input: Option<u64>, read: Option<u64>, write: Option<u64>, output: Option<u64> }`, `Profile` for the three labels, transient `CandidateEvent { profile, identity: Option<String>, counts }`, and serializable `ProbeReport { profile: Profile, counts: UsageCounts, accepted: u64, duplicates: u64, conflicts: u64, covered_input: u64, covered_read: u64, complete: bool }`. Aggregate a count to null if any accepted observation lacks that field; covered_input/read sum only observations with both values known. With no accepted observations, counts are null and complete is false. Conflict exclusion sets complete=false. The measurement driver must propagate rejected candidate records, oversized frames, partial tails and exhausted budgets into explicit coverage fields and complete=false; benign non-usage records alone do not reduce completeness. None/error paths must never silently erase these coverage gaps. `CandidateEvent` must not implement Serialize/Debug. Public probe items get doc comments.

Produce `parse_candidate(profile: Profile, line: &[u8]) -> Result<Option<CandidateEvent>, ProbeError>` and `fold_unique(profile: Profile, events: &[CandidateEvent]) -> Result<ProbeReport, ProbeError>`. fold_unique accepts only Claude/native profiles and rejects cumulative or mixed-profile input; cumulative comparisons use delta_cumulative alone. Errors use controlled codes, never serde/source excerpts. Define `Origin::{VerifiedStart, Uncertain}` and `Delta::{Usage(UsageCounts), Repeated, Uncertain}` for `delta_cumulative(previous: Option<UsageCounts>, current: UsageCounts, origin: Origin) -> Delta`.

- [x] Create the minimal standalone manifest/test harness, then write failing production-analogue tests: Claude `100 ordinary + 60 read + 20 write = 180 input`; duplicate message contributes once; a conflicting repeat removes its previous contribution and marks incomplete coverage. Missing read/write leaves total input unknown, distinct from a known-zero cache response.
- [x] Add native Codex tests: count only `payload.usage`, not `turn_token_usage`/`thread_token_usage`; input `150` with `80` cached stays `150`; repeated response IDs count once across copied/forked envelopes. Unknown/missing IDs are unsupported. Reject mixed native/cumulative profiles instead of automatically switching or combining streams.
- [x] Add cumulative comparison tests: verified-start totals `100, 100, 150` contribute `150`, not `350`; first total with uncertain origin contributes no guessed history; counter decrease is uncertain; `info:null` adds no usage. Missing optional write counts stay null even though the upstream type defaults them. Do not add reasoning tokens again to output.
- [x] Add negative/overflow/contradictory count and duplicate-key tests, escaped identity strings, ignored arbitrary metadata and nested content sentinels. Enforce nonempty identities up to 256 decoded UTF-8 bytes for the probe; unsupported identities affect coverage instead of being retained arbitrarily. Raw unknown fields are selectively ignored, never materialized into exported reports.
- [x] Run `cargo test --manifest-path tools/transcript-evaluation/Cargo.toml`; expect a compile/test failure for missing accounting implementation, not a missing manifest.
- [x] Test a valid record mixed with an unsupported identity, malformed candidate or oversized frame: retain supported counts but report the gap and incomplete coverage. Also test that benign non-usage records do not create a false gap.
- [x] Implement the standalone crate, fixtures and functions; enable `forbid(unsafe_code)` and document public items. Pin source links in the fixture README, generate the isolated Cargo.lock and keep product Cargo files unchanged. Run the probe tests with `--locked` and `cargo +1.88.0 check --manifest-path tools/transcript-evaluation/Cargo.toml --locked`, and serialize every success/error report: assert all content and identity sentinels are absent. Prefer native records only if the source qualification passes; cumulative support remains a separately reported comparison candidate. Commit `test: qualify provider cache usage accounting`.

## Task 2: Measure bounded framing before choosing production limits

**Files:** `src/reader.rs`, `src/main.rs`, `tests/qualification.rs` in the probe.
**Interfaces:** `read_step<R: std::io::BufRead>(source: &mut R, cursor: &mut ReaderCursor, budget: &mut ReadBudget) -> Result<Frame, ProbeError>`, with `Frame::{Record(Vec<u8>), PartialTail, DiscardedOversize, BudgetEnd, Eof}`. `ReaderCursor` contains committed byte offset and discard mode; buffers are transient. `ReadBudget` owns remaining bytes and completed-line count. Define shared Scenario/ProbeReport in lib.rs once. Add `ReaderStats { bytes_read: u64, lines_completed: u64, records_returned: u64, oversized: u64, partial_tails: u64, peak_record_capacity: usize }` and `Measurement { scenario: Scenario, report: ProbeReport, reader: ReaderStats, elapsed_ns: u128 }`; only these controlled fields reach JSON. A PartialTail/BudgetEnd terminates the current invocation.

**Probe parameters, not adopted product defaults:** 64 KiB reader buffer; 1 MiB retained line including LF; 10 MiB read per invocation; 1,000 completed lines including ignored/malformed lines; JSON nesting limit 128, including ignored fields. Test/enforce this explicitly; do not assume selective skipping inherits a parser recursion check. Numerical limits are frozen only by the measured decision in Task 3; no production code may use these as approved defaults yet.

- [x] Add failing boundary tests at line cap minus one/equal/plus one, LF/CRLF, invalid UTF-8/JSON, nesting boundaries, and a partial tail completed on a later invocation. A partial tail leaves the last complete-LF offset unchanged; reopen/reposition the synthetic reader at that committed offset on the next invocation.
- [x] Add an 8 MiB record spanning several invocations with a 2 MiB test byte budget: retain no more than the cap, persist simulated discard progress, count the skipped record once at LF and never parse its suffix. All input bytes count against the byte budget; every complete line counts against the line budget. Test a later valid record is eventually read.
- [x] Run the new reader tests before implementation; expect FAIL for missing framing/budget behavior.
- [x] Implement streaming framing and the `--scenario all --json` measurement entry point; reject all other input/path arguments before work. Test rejection with isolated sentinel files, preserving their contents and never echoing their paths/data. Wrap the synthetic underlying Read in a byte-limited reader before the 64 KiB buffer and verify actual underlying bytes read, including prefetch, stay within the per-invocation cap. Repeated calls may consume only each call's budget; release a processed record before retaining the next. Stress generators must stream repeated bytes instead of preallocating giant input strings, so fixture generation does not invalidate memory measurements.
- [x] Run release-build scenarios for normal candidate records, ignored content, many small lines, deep JSON, partial tails and large records. Record toolchain/target, input sizes, skipped/processed counts, peak retained buffer capacity, per-call bytes/lines, elapsed time and macOS process RSS via `/usr/bin/time -l`. Do not infer universal latency or real-client record-size distributions from invented data.
- [x] Assert limits and expected outcomes, not machine-speed thresholds; fail if a within-cap eligible fixture is skipped or any bound/sentinel invariant breaks. Commit `test: measure bounded transcript framing`.

## Task 3: Close qualification and hand off the next implementation unit

**Files:** `docs/evaluations/transcript-ingestion/qualification.md`, fixture README, this plan's completed steps and v0.4 delivery index.
**Interfaces:** the report records a decision per schema (`qualified candidate`, `needs evidence`, or `rejected`), source/corpus/toolchain pins, actual measured limits/costs and remaining gates. A qualified candidate is not automatically live-client support or production adoption.

- [x] Run `cargo fmt --manifest-path tools/transcript-evaluation/Cargo.toml --check`, warnings-denied Clippy, locked tests and Rust 1.88 check for the probe. Also run all repository quality gates: root fmt, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo doc --no-deps`.
- [x] Produce content-free measurement JSON and the human decision report. Compare native versus cumulative Codex accounting without mixing them; qualify persisted-wire representability separately from actual writer emission/completeness. Keep Claude adoption pending unless versioned, explicitly approved envelope evidence is obtained. A missing gate is a recorded non-adoption result, not permission to inspect private logs.
- [x] Freeze reader limits only where measured evidence supports them; if limits or interface assumptions fail, revise this written plan and review the change before production planning. No arbitrary blanket no-loss, exact billing or performance guarantee follows from the probe.
- [x] Independently review the final probe and report; record important counterexamples/fixes and user-visible limitations in its PR. No runtime feature/version tag is created by qualification.
- [x] Production follow-up closed by the merged ingestion and reporting slices: separate consent, private transactional state, bounded fair scans, copy/replay deduplication, independent reset, counts/coverage and explicit pricing are implemented and tested. See [usage and privacy limits](../../content/reference/transcripts.md), [installed-client evidence](telemetry-evidence.md#installed-client-acceptance-on-this-mac-2026-10-22) and [reporting validation](reporting.md). The original planning handoff is superseded by those reviewed implementations; no broader layout or billing claim is added.

## Execution recommendation

Use inline implementation with one independent whole-probe review: the units share small types and there is no benefit in parallelizing edits to the same crate. Human approval of this written plan and confirmation of execution approach precede probe code. The qualification result then informs the production-ingestion plan; it does not silently approve that later implementation.

## Execution record — 2026-10-20

User approved inline execution. Accounting and framing are separate code commits; [qualification results](../../evaluations/transcript-ingestion/qualification.md) and [measurement JSON](../../evaluations/transcript-ingestion/measurements.json) record the run. A small validation module and separate framing/CLI test files keep responsibilities focused. Scenario is private to the CLI because no library consumer needs it. The probe-only serde_json `unbounded_depth` feature enables our independently checked 128-container boundary; product dependencies are unchanged.

Synthetic bounds pass, but no production limits are frozen: real-client envelope evidence and size distributions remain pending. At qualification time, production ingestion was the next review unit. The merged ingestion/reporting work subsequently closed that handoff, as recorded above; the original probe alone still makes no production-runtime claim.
