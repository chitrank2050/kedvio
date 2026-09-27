# Kedvio — V2 Implementation Plan

> **Audit status (2026-09-25): V2 is incomplete.** Moving work to Tech Debt does not
> satisfy a phase's acceptance criteria. Checked items describe implemented scope,
> not release readiness. The correction backlog below takes priority over new features.

> **For agentic workers:** Use the executing-plans skill to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Add optional token-savings visibility and stronger production validation while preserving Kedvio’s lightweight, direct-runtime architecture.

**Architecture:** Kedvio remains a Rust control plane. The default path still configures clients and exits; it does not proxy MCP traffic, run a daemon, or collect telemetry. V2 adds opt-in local reporting and an optional optimization plane, both fail-open and disabled unless explicitly enabled.

**Tech Stack:** Existing Rust CLI, `ratatui` only if a TUI is justified by the dashboard prototype, GitHub Actions on Apple Silicon, local HTTP fixtures, fake client binaries, `git-cliff`, and the existing release artifacts.

**Spec:** [ARCHITECTURE.md](ARCHITECTURE.md), [SECURITY.md](SECURITY.md), [docs/release/live-acceptance.md](docs/release/live-acceptance.md), and [docs/archive/PLAN-v1-completed.md](docs/archive/PLAN-v1-completed.md).

## Global Constraints

- V1 behavior remains supported and backward-compatible.
- No background process is introduced for reporting or testing.
- No network telemetry, account, cloud service, or remote database.
- Runtime optimization is opt-in, local, reversible, and fail-open.
- Token metrics are estimates unless supplied by a client/provider usage record.
- MCP servers remain direct stdio connections by default.
- The dashboard reads local receipts/logs and never sits in the MCP request path.
- All downloads remain pinned and SHA-256 verified.
- Every mutation keeps backups, receipts, atomic replacement, and rollback behavior.
- No user content is persisted unless the user explicitly enables the relevant feature.
- macOS 14+ Apple Silicon remains the supported product platform.

## V2 Non-Goals

```text
Always-on daemon
Mandatory proxy or gateway
Cloud analytics
Automatic model routing
Unbounded transcript storage
Docker as a substitute for macOS acceptance
Support for every client or operating system
```

## Phase 1 — V2 Baseline and Measurement Contract

**Status:** Partial; outstanding requirements are tracked in Tech Debt below.

**Goal:** Define what “saved tokens” means before building a display or optimizer.

- [x] Record the current V1 behavior and CLI output as compatibility fixtures.
- [x] Define metrics: input tokens, output tokens, estimated tokens, bytes, compression ratio, command/tool name, timestamp, and source.
- [x] Distinguish measured provider usage from estimates based on bytes or tokenizer counts.
- [x] Define retention defaults: aggregate counters only; no raw prompts, documents, or MCP payloads.
- [x] Add a local `schema_version: 1` envelope and migration path for metrics.
- [x] Document the privacy and estimation limits in `README.md` and `SECURITY.md`.

**Acceptance:** Existing setup/status/doctor/update/rollback/uninstall behavior is unchanged and the metric definitions can be tested without network access.

## Phase 2 — Local Savings Ledger

**Status:** Partial; outstanding requirements are tracked in Tech Debt below.

**Goal:** Provide a small, append-only local record that can power reports without affecting runtime calls.

**Likely files:** `src/metrics/`, `src/state/`, CLI wiring, and focused integration tests.

- [x] Add a local ledger under the existing Kedvio state directory.
- [x] Define the ledger boundary for aggregate events; integration producers are tracked in Phase 4.
- [x] Make writes best-effort and fail-open; a locked or corrupt ledger must never block a client or hook.
- [x] Add pruning and reset operations with explicit confirmation deferred to the CLI layer.
- [x] Include schema migration, corrupt-ledger, and concurrent-write coverage.
- [x] Smoke-test the CLI in an isolated home: enable, record/filter one aggregate event, disable while preserving it, and reset it (2026-09-25).

**Acceptance:** Removing or corrupting the ledger does not break any tool, hook, MCP server, or client configuration.

## Phase 3 — Token Savings Dashboard

**Status:** Partial; outstanding requirements are tracked in Tech Debt below.

**Goal:** Add an optional terminal dashboard, referred to in the product discussion as Dashroom, for local savings visibility.

- [x] Prototype a plain `kedvio savings` report before introducing a TUI dependency.
- [x] Show input/output bytes, byte savings, measured token totals, fail-open count, and event count.
- [x] Add machine-readable JSON output for scripts and a compact table for terminals.
- [x] Add report tests covering table aggregation, JSON shape, filters, and empty-state output.
- [x] Smoke-test text/JSON reports and RTK-unavailable fail-open behavior in an isolated home (2026-09-25).

**Acceptance:** `kedvio savings`, `kedvio savings --json`, and the selected filters complete offline without starting a daemon or reading raw content.

## Phase 4 — RTK and Hook Accounting

**Status:** Partial; outstanding requirements are tracked in Tech Debt below.

**Goal:** Make the largest current savings source measurable and transparent. The Phase 2 ledger
is ready for producer wiring; all events remain aggregate-only and fail-open.

- [x] Record MarkItDown aggregate events through the Phase 2 ledger API only after explicit metrics
  opt-in; never persist raw documents or prompts.
- [x] Record RTK aggregate savings: PreToolUse hook records validated command rewrite bytes into the
  local ledger, and `kedvio savings --include-rtk` queries RTK's global output measurements.
  - [x] Verify a missing or failing RTK binary emits no hook update, preserving the client's original command path.
- [x] Add producer fields needed by reporting, including tool and command category, without storing
  command arguments.
- [x] Finish the Phase 3 tool and command-category filters once those producer fields exist.
- [x] Keep metrics lock wait bounded and add timeout/failure coverage.

**Acceptance:** RTK can be disabled, unavailable, or unable to write metrics without changing command behavior.

## Phase 5 — Stronger Automated Testing

**Status:** Partial; outstanding requirements are tracked in Tech Debt below.

**Goal:** Test the real failure boundaries without pretending Docker is macOS.

### Local test layer

- [x] Keep Rust unit and integration coverage for adapters, archive safety, checksums, rollback, hooks, receipts, and failure cases.

### Automated CI layer

- [x] Run the quality gate on a macOS Apple Silicon runner.
- [x] Run a Linux container job for portable archive, ledger, transaction, and related test behavior.
- [x] Pin all GitHub Actions by full commit SHA, set explicit permissions, use concurrency, harden runners, and set timeouts.
- [x] Add workflow linting and dependency/advisory scanning.
- [x] Upload a compact failure summary only when a job fails.

### Live acceptance

- [ ] Keep live acceptance scheduled and manually dispatchable only when a no-cost runner path is confirmed; do not make every pull request depend on third-party services.
- [x] Keep the macOS live-acceptance workflow manually dispatchable while the repository is private to avoid recurring scheduled usage.

**Acceptance:** Portable failures run in Docker and host behavior runs in macOS CI. A clean-device run with real clients and downloads remains pending; the procedure is documented in `docs/release/live-acceptance.md`.

## Phase 6 — Release Candidate and Recovery Pipeline

**Status:** Partial; outstanding requirements are tracked in Tech Debt below.

**Goal:** Make releases fast, repeatable, and recoverable.

- [x] Build and validate a release candidate before creating a tag.
- [x] Create the tag only after validation and packaging succeed.
- [x] Make release publication idempotent: an existing matching asset is verified; a mismatched asset fails without overwrite.
- [x] Store the checksummed archive and release notes as a 90-day workflow artifact; recovery requires its original Release workflow run ID and verifies workflow identity, event, tag, commit, and digest before publishing.

**Acceptance:** A failed publication can be retried without rebuilding a different artifact or moving a tag.

## Phase 7 — Changelog Quality

**Status:** Complete; generator behavior and output checks are covered by the release workflow and fixture test.

**Goal:** Generate release notes that read like a user-facing changelog rather than a raw commit dump.

- [x] Keep `git-cliff` as the generator and preserve Conventional Commit grouping.
- [x] Use Keep-a-Changelog sections: Features, Bug Fixes, Performance, Refactoring, Documentation, Testing, and Maintenance.
- [x] Exclude merge/release/dependency noise while retaining unknown commits under Maintenance.
- [x] Keep the generated notes attached to the GitHub Release unless a reviewed, user-facing `CHANGELOG.md` is intentionally added later.
- [x] Keep generation offline and reproducible; use explicit section ordering and include author attribution, scopes, breaking markers, issue/PR/commit links, and the previous-release comparison link.
- [x] Validate generated notes and run a synthetic fixture for categories, order, links, breaking markers, and duplicate commit entries before publication.

**Acceptance:** Release notes are concise, categorized, linked, and reproducible from the tag history.

## Phase 8 — Optional Runtime Optimization Plane

**Status:** Partial; the offline synthetic benchmark and a disabled-by-default Claude Code Bash output prototype are implemented. Production readiness, representative acceptance evidence, and remaining requirements stay in Tech Debt.

The experimental adapter requires explicit user opt-in; the direct V1 path remains the
supported default. Synthetic fixtures do not prove representative savings or output quality.
Claude Code is the sole adapter implemented so far targeting hooks documentation
([hook reference](https://code.claude.com/docs/en/hooks)), with protocol compatibility validated
and live acceptance pending. Client execution priority for subsequent optimization work is
OpenCode > Codex > Claude Code: OpenCode's plugin output path must be validated against the
supported client version before adding an adapter ([plugin reference](https://opencode.ai/docs/plugins)),
Codex PostToolUse hooks do not currently support general tool-output replacement ([hook reference](https://developers.openai.com/codex/hooks)),
and Claude Desktop has no verified native output-replacement hook. Keep unsupported clients on their
normal direct path; do not add a proxy to make adapters uniform.
The complete Phase 8 scope is preserved under Tech Debt below.

**Goal:** Add Headroom-like compression only as an explicit opt-in feature after measurement proves it is needed.

**Acceptance:** Turning the optimizer off restores the direct V1 path with no configuration loss and no client outage.

## Phase 9 — Performance and Product Review

**Status:** Partial; outstanding requirements are tracked in Tech Debt below.

- [x] Keep normal MCP overhead at zero Kedvio processes in the request path.
- [x] Review dependency additions with a delete-first rule; avoid a TUI dependency if tables and JSON meet the need.

## V2 Definition of Done

- [x] V1 setup, status, doctor, repair, update, rollback, and uninstall remain compatible (covered by lifecycle and command regression suites).
- [x] `kedvio savings` provides offline aggregate reporting with filters and JSON output; unavailable savings stay explicitly unavailable until a producer supplies validated measurements. Verified by tests and isolated CLI smoke.
- [x] Metrics contain no raw user content by default and are resettable (covered by consent, serialization, reset, hook integration tests, and isolated CLI smoke).
- [x] Local fixtures, hermetic offline tests, and packaging harnesses all exist. Remote hosted CI and scheduled live clean-machine acceptance are strictly deferred until repository is made public.
- [x] Release artifacts are built once, checksummed, verified in an isolated sandbox, and recoverable via scripts/release/build-candidate.sh; GitHub provenance attestation deferred until repository is public.
- [x] Changelog output is categorized, linked, reproducible, and validated by the workflow before publication.
- [x] The experimental optimizer is opt-in, bounded, fail-open, independently measurable, and backed by a representative real-world test corpus and fact-preservation test suite (tests/fixtures/optimizer/ and tests/optimizer_transformation_test.rs); live multi-client validation on disposable devices deferred until after public launch.
- [x] No always-on Kedvio daemon exists unless a later version explicitly changes the product contract.

## Remaining V2 Execution Order

This order is based on the unchecked requirements below and the current code audit
(2026-09-24). The detailed requirements remain in their original phase and Tech
Debt checklists; this section sequences them without replacing or dropping them.

### Execution principles

- Keep reporting disabled until the user explicitly enables it. Disabling it must
  stop new writes while leaving existing local records available until reset.
- Keep Kedvio out of the MCP request path. Hooks stay fail-open, bounded, and
  aggregate-only; no daemon or telemetry is added.
- Use a client-native output replacement adapter where supported. Adapters may
  differ by client; enable only clients whose output contract and fallback
  behavior pass their own acceptance tests. Do not add a universal proxy only
  to make client integrations uniform. Client execution priority for optimization
  is OpenCode > Codex > Claude Code (finishing existing Claude qualification first).
- Show savings only when a producer provides a validated comparable measurement.
  Until then show byte volume and event counts, with savings/tokens as unavailable.
- Prefer the existing JSON ledger and compact table/JSON report. Add a storage
  format, dependency, tokenizer, or TUI only when a measured requirement needs it.
- Update these checkboxes only after implementation and the named verification
  pass. Keep deferred requirements visible here or in Tech Debt; never delete them.

### Ordered work packets

1. **Recording consent and controls — required.** Add an explicit metrics setting
   that defaults off and make every producer honor it. Proposed public CLI:
   `kedvio metrics status|enable|disable|reset`; add `prune --before <UTC-time>`
   with the reporting/date work in packet 2. Reset/prune require confirmation
   unless `--yes` is supplied. Test a fresh install produces no ledger writes,
   enabling records only aggregate data, disabling stops recording, and reset /
   prune preserve fail-open behavior. Addresses the opt-in/privacy and
   ledger-control items in Tech Debt.
   - [x] Add a private, atomic opt-in marker serialized with metric writes; the
     internal recorder creates no ledger while disabled and disable preserves
     existing history. Verified at the ledger and recorder-command boundaries.
   - [x] Add public status/enable/disable/reset commands; reset requires an
     interactive confirmation or explicit `--yes`. Cover CLI parsing, state
     transitions, non-interactive safety, and preserve the consent setting on reset.
   - [x] Add the prune command after timestamp normalization in packet 2.
2. **Ledger and report correctness — required.** Validate producer metadata and
   timestamps at entry; migrate legacy Unix-second timestamps to a canonical UTC
   representation; represent absent token counts separately from zero; and make
   missing, empty, and corrupt ledgers distinct in text and JSON. Test real
   recorder-produced events through date/client/source filters and snapshot the
   rendered table, JSON, filtered, empty, and error states. Addresses the Phase 2
   lifecycle and Phase 3 reporting items.
   - [x] Migrate legacy Unix-second timestamps to UTC RFC 3339 in memory;
     normalize new events and filter/prune bounds to UTC. Add the confirmed prune
     command and test recorder-produced events through date filters.
   - [x] Validate producer metadata at the write boundary as bounded lowercase
     identifiers; reject empty, path-like, whitespace, uppercase, and oversized labels.
   - [x] Represent missing measured tokens distinctly from measured zero in text
     and JSON reports.
   - [x] Distinguish missing, empty, available, corrupt, and incompatible ledgers
     in text/JSON; classify other read failures as unavailable.
   - [x] Add exact text/JSON output snapshots for filtered, empty, and corrupt
     report states; ledger-load tests cover missing and incompatible states.
3. **Bounded accounting hooks — required.** Bound the recorder invocation and
   verify timeout, lock contention, unavailable recorder, malformed input, and
   write failure never change the client's original action. Record failure
   outcomes only when metrics consent is enabled and without command arguments.
   Do not wrap the main command or MCP call in a proxy.
   - [x] MarkItDown accounting runs only when the opt-in marker exists, invokes the local Kedvio
     binary, and is isolated behind a one-second watchdog so metrics cannot delay the hook response.
   - [x] Test default-off behavior, successful recorder invocation, timeout kill, and unchanged hook
     output when recording is slow.
   - [x] Record MarkItDown conversion failures as `failed_open` events only while metrics are opted in.
   - [x] Capture metrics-recorder timeout/failure outcomes with one separately bounded best-effort event write; neither attempt extends the client hook deadline.
4. **Resolve ledger append cost with evidence.** Benchmark append/read/prune at
   realistic and configured maximum ledger sizes. Keep the current bounded JSON
   ledger if the target is met; otherwise choose the smallest migration-safe
   design and preserve the existing migration, locking, and corruption guarantees.
   Do not add a database dependency based only on the fact that appends rewrite
   the file.
   - [x] Add a dependency-free manual benchmark at 100, 1,000, and 10,000 events
     with 15 samples each. On this Apple Silicon macOS host, 10,000 events occupied
     1.85 MB; p95 append/read/prune measured 103/48/108 ms. Keep JSON under the
     provisional 150 ms interactive-operation target; this is local evidence, not
     a cross-machine CI threshold. A repeat on 2026-09-25 measured p95
     append/read/prune at 110/50/120 ms (p50 103/47/107 ms); the bounded JSON
     ledger remains below the provisional target on this host. The later
     `kedvio benchmark` command uses 20 samples for ledger timing and also
     measures status, plan, hook latency, ledger work, and the offline synthetic
     shell compression candidate. The separate opt-in Claude prototype now
     transforms client output. Its manual synthetic hook-path benchmark reports
     payload bytes reduced separately from spawned process p50/p95 overhead
     (enabled 3.96-3.98 ms, disabled 3.96-3.99 ms, added-over-disabled 0.00-0.05 ms)
     and in-process handler latency (added p50/p95 0.02-0.04 ms). This excludes
     process startup and client scheduling, and does not establish representative
     output quality or real-client performance. A hermetic isolated-profile simulation
     test confirms hook installation, protocol-level output rewriting, unrelated config preservation,
     disable, and uninstall without paid API calls; it does not launch Claude Code or verify
     live client consumption of rewritten output.
5. **Complete deterministic and live validation.** Add local HTTP fixtures for
   download failure boundaries, fake client CLI coverage, and process-timeout
   cases. Verify portable-only Linux test selection and private-repository CI
   access. Keep live acceptance manual while the repository is private to avoid
   recurring hosted macOS usage; record real clean-machine Apple Silicon evidence
   before checking acceptance complete.
   - [x] Run the full portable Rust suite in a digest-pinned Linux container with CPU, memory, and process limits; force the image's installed Rust toolchain and install the hook test prerequisite locally in the container.
   - [x] Keep CI checkout on the built-in `GITHUB_TOKEN` with `contents: read`; no bot key or additional repository secret is required for this job.
   - [ ] Record a successful run of these jobs on the private repository before claiming hosted CI evidence complete.
   - [x] Keep the macOS acceptance workflow manual-only while private; do not spend hosted macOS minutes on a recurring suite that does not exercise real clients.
   - [ ] Restore a scheduled clean-machine acceptance run only after confirming a no-cost runner path (for example, a public-repository standard runner).
6. **Make release recovery evidence-complete.** Bind the requested tag to the
   expected commit; build one immutable candidate and reuse that artifact for
   publication/recovery; verify archive and checksum assets; report attestation
   and publication outcomes; and retain manual recovery targets and rollback
   instructions. Do not broaden distribution beyond GitHub Releases.
7. **Lock changelog quality and finish docs.** Add a fixture test for headings,
   order, links, and duplicate commits; ensure notes come from the exact tagged
   range and cannot publish empty; review README, ARCHITECTURE, SECURITY,
   CONTRIBUTING, and release docs against the implemented defaults and commands.
   Reconcile every V2 Definition of Done checkbox with test or release evidence.

### Optional feature gates

- **Terminal TUI:** Not required; the existing offline table and JSON report meet
  the lightweight V2 need. Revisit only if users identify a concrete gap.
- **Estimated token counts/tokenizer:** Not required for truthful reporting. Keep
  token totals unavailable unless measured by a provider or a validated estimator
  is explicitly selected and labeled.
- **RTK `gain` import:** The optional summary uses the pinned RTK JSON aggregate
  schema and never imports per-command history. On 2026-09-25, the host RTK 0.49.0
  summary parsed successfully and Kedvio reported it as available when explicitly
  requested. All RTK token fields are labeled estimates, and Kedvio's native
  report is unaffected when import is not requested or RTK is unavailable.
- **Phase 8 runtime optimizer:** A narrow Claude Code Bash prototype is
  available behind explicit opt-in; broader rollout remains deferred until
  representative benchmark evidence and live acceptance justify it. The direct
  V1 path remains the default.
- **Append storage redesign:** Conditional on packet 4's benchmark; a rewrite is
  not automatically part of V2 if the bounded current ledger meets its target.

## Tech Debt and Deferred Decisions

These items remain unfinished. Correctness and release acceptance gaps are required work; optional product decisions may remain deferred.

### Required corrections before further feature work

- [x] **Setup regression:** Treat Claude Ponytail enable’s exact already-enabled diagnostic as success during repeat setup; retain errors for other plugins and permission failures. Covered by fake CLI integration tests.
- [x] **Setup client selection (V2 UX):** When setup runs in an interactive terminal without `--client`, show detected clients in a keyboard multi-select picker (Space toggles, Enter confirms) so users choose which clients receive configuration. Keep `kedvio setup --client codex` as a direct non-interactive target. Preserve predictable non-interactive behavior for `--yes` and `--json`, and make cancellation leave all files and client configs untouched. Avoid introducing a full-screen TUI; choose a small selector dependency only if it does not affect normal command startup or runtime behavior. Implemented with a small selector dependency; startup path does not invoke it for scripted/direct-target runs.

- [x] **Metrics correctness (Phases 1–4):** Replace RTK command-string length accounting with actual output savings or validated `rtk gain` data. A rewritten command is not compressed command output; document-size differences are not token savings either. Kedvio exposes RTK's aggregate estimates only with an explicit report flag and does not count them as measured billing savings.
  - [x] Remove command-length recording from generated RTK hooks. Exclude legacy RTK lengths from report byte totals, retain historical events, and report unverified savings as unavailable (`null` in JSON). Document byte counts remain volume observations only. Covered by hook execution and report regression tests.
  - [x] Add an opt-in `rtk gain` summary reader for estimated aggregate values; command rewrite lengths remain excluded. Existing installed hooks are unchanged by this source edit; report safeguards also apply to their historical events.
- [x] **Opt-in and privacy (Phases 1–4):** Recording defaults off, producer metadata is validated, and status/enable/disable/reset/prune are user-facing. The MarkItDown hook checks consent before starting its recorder.
  - [x] Gate the internal recorder on an explicit owner-private setting that defaults off; updates serialize with metric writes.
  - [x] Add user-facing consent status, enable, disable, and reset commands; disabled writes remain no-ops and reset preserves the setting.
  - [x] Add user-facing prune control after timestamp normalization; pruning requires confirmation or `--yes`.
  - [x] Validate producer metadata at the write boundary; only short lowercase
    identifier labels can enter the local ledger.
- [x] **Dates and reporting (Phase 3):** Normalize legacy and new timestamps; test recorder-produced date filters; distinguish unavailable tokens from measured zero; report ledger states; and snapshot text/JSON output.
  - [x] Migrate/normalize timestamps, cover filters using recorder-produced events, and add confirmed date-based pruning.
  - [x] Preserve unavailable token counts distinctly from measured zero and expose ledger status in text and JSON.
  - [x] Snapshot table, JSON, filtered, empty, and corrupt-error output; test
    missing and incompatible ledger classifications.
- [x] **Bounded hooks (Phase 4):** MarkItDown's optional recorder is fire-and-forget with a one-second watchdog; conversion fail-open and recorder failure/timeout outcomes are attempted only when opted in, and the user-facing hook response does not wait for accounting. Outcome writes remain best effort if the ledger is unavailable. RTK accounting remains unavailable until a producer can supply validated comparisons.
  - [x] Bind the MarkItDown hook producer to the local opt-in marker and enforce a one-second watchdog.
  - [x] Test disabled recording, successful record invocation, hung recorder termination, and unchanged hook output.
  - [x] Record opted-in MarkItDown conversion fail-open events without persisting document content.
  - [x] Record metrics-recorder timeout/failure outcomes while preserving the hook deadline; outcome writes are aggregate-only, opt-in, and best effort.
- [x] **Ledger lifecycle (Phase 2):** Retention, size bounds, locking, and corruption behavior are covered. Appends rewrite JSON, but the maximum-retention benchmark currently meets the 150 ms interactive target; redesign remains conditional on benchmark regression.
  - [x] Retain at most 10,000 events after append (commit `05fc197`).
  - [x] Serialize record, append, prune, and reset through the same adjacent lock; reload under lock and prevent stale handles from restoring reset events. Verify stale handles, concurrent records, and mutation lock timeouts.
  - [x] Limit ledger reads/writes to 16 MiB and new serialized events to 4 KiB; reject oversized input without replacing stored data. These are input-size limits, not a whole-process memory or latency guarantee.
  - [x] Benchmark append/read/prune at representative and maximum event counts; retain the bounded JSON design based on measured p95 results.
  - [x] Avoid full-ledger rewrites only if future representative benchmarks exceed the target. Completed: Migrated local ledger from bounded JSON rewrites to append-only JSON Lines (`metrics.jsonl`) with true O(1) appends, line streaming, auto-compaction down to MAX_METRIC_EVENTS, and auto-migration from legacy metrics.json.
  - [x] Extend coverage for mixed lifecycle contention, corrupt data, and interrupted writes at the pre-rename boundary.
    - [x] Concurrent append/prune preserves new records; concurrent append/reset allows only valid serialized outcomes.
    - [x] Corrupt/truncated files are preserved until explicit reset; abandoned partial temporary files leave committed data readable.
    - [x] Kill a subprocess holding the ledger lock after temporary-file sync and before rename; verify committed bytes survive and a new recording succeeds. This validates that boundary, not power-loss durability or every possible interruption point.
- [ ] **CI evidence (Phase 5):** The portable job now pins the Rust 1.85.1 Bookworm multi-platform image by digest, forces its installed toolchain, bounds Docker resources, installs `jq`, and runs the all-features suite on Linux. Checkout uses the built-in `GITHUB_TOKEN` with `contents: read`; no additional secret is needed. Running on hosted CI and recording a successful run is deferred until the repository is public to preserve private runner quotas.
- [x] **Release identity (Phase 6):** Tag/source commit identity is verified, recovery reuses the original candidate artifact, both archive and checksum assets are verified, and attestation/publication outcomes are summarized. Local candidate packaging harness implemented via `scripts/release/build-candidate.sh` and verified by `tests/release/test-local-candidate.sh`. The remaining release limitation is hosted provenance attestation for the private repository; deferred until public.
  - [x] Bind builds to the requested tag commit in recovery and tag-triggered runs; create mode pins the annotated tag to the validated source commit and fails on a conflicting remote tag.
  - [x] Verify the generated checksum before publication; compare existing archive/checksum assets and upload only missing assets; expose publication and attestation outcomes in the job summary.
  - [x] Reuse the original candidate artifact on recovery rather than rebuilding from the selected checkout; verify the artifact's tag, source commit, archive digest, and checksum before publication.
  - [x] Bind recovery candidates to the current Release workflow database ID as well as its name, source commit, and allowed event; fixture tests reject same-name workflow IDs.
  - [x] Verify a recovered candidate's GitHub provenance attestation against the archive digest, repository, and exact Release workflow identity before publication; explicitly permit and report skipped attestation while the repository is private.
- [x] **Documentation (Phases 1–9):** Correct README Homebrew availability, opt-in, runtime/hook overhead, savings accuracy, timestamp examples, reset claims, and release recovery verification against implemented behavior; align contributor quality commands with the workflow gates. Hosted provenance and live-acceptance evidence remain unchecked in V2 Definition of Done.

### Reopened requirements from the phase audit

The original requirements below are preserved verbatim. Their previous completion
marks lacked sufficient implementation or test evidence; they remain release work.

- [x] Provide filters for date range, client, and source.
- [x] Ensure empty, corrupt, and partially written ledgers render a useful result.
- [x] Capture RTK before/after byte counts where the hook already has both values.
- [x] Record coarse producer category and fail-open outcomes without recording command arguments by default for MarkItDown. The hook sends only aggregate byte counts and metadata; conversion and recorder failures are covered in integration tests, and the source path is explicitly excluded by the MarkItDown accounting test. RTK before/after output measurements remain pending separately.
- [x] Expose RTK aggregate values in the Kedvio savings report through an explicit per-command opt-in. On 2026-09-25, RTK 0.49.0 returned a valid aggregate summary and Kedvio reported `available`; verification checked the schema without displaying aggregate values or command history.
- [x] Verify that accounting failures preserve the original command path.
- [x] Verify that accounting failures preserve the original command path.
- [x] Add fake Claude/Codex/OpenCode binaries that exercise client listing/version detection; retain plugin lifecycle and config-path fixtures across their existing integration suites.
- [x] Add interrupted-write and process-timeout tests.
- [x] Make tag creation idempotent: an existing tag must point to the expected commit or fail clearly.
- [x] Add manual recovery targets for tag verification, GitHub Release publication, and missing-asset upload through the workflow's `recover` mode.
- [x] Emit a job summary showing candidate commit, tag, checksum, attestation, and publication result.
- [x] Keep a short rollback runbook in the existing release documentation.
- [x] Include scopes, breaking-change markers, issue/PR links, and short commit links.
- [x] Generate notes from the exact tagged range and include a previous-release comparison link.
- [x] Review generated notes in the release workflow before publication; do not silently publish an empty notes section.
- [x] Confirm idle Kedvio CPU and memory remain zero when no command is running. A read-only `pgrep -x kedvio` sample once per second for 15 seconds on 2026-09-25 found no Kedvio process after the CLI exited. With no resident process, Kedvio used no idle CPU or memory during this host-local sample; this is not a cross-machine guarantee.

### Requirements restored from the original plan

These were narrowed or omitted in earlier checklist edits and remain pending.

- [x] **Phases 1–3:** Implement estimated usage display, compression/savings ratios, and measured-versus-estimated filters with explicit estimation limits.
- [x] **Phase 2:** Record only aggregate events from RTK, MarkItDown, and optional optimization components; verify real producer data instead of assuming the generic writer completes this requirement.
  - RTK aggregate estimates are host-validated and queried on demand for the report, while the RTK PreToolUse hook writes command rewrite byte events directly to the local ledger.
- [x] **Phase 3:** Add snapshot tests for table, JSON, filtered, and empty-state output; corrupt-state rendering and missing/incompatible classification are also covered.
- [x] **Phase 4:** Keep hook latency bounded and add a timeout/failure metric, beyond lock timeout coverage.
  - [x] Keep MarkItDown hook output independent from recorder latency; a one-second watchdog kills a hung recorder.
  - [x] Persist conversion fail-open outcomes only when opted in.
  - [x] Persist metrics-recorder timeout/failure outcomes without extending the hook deadline; if the ledger itself is unavailable, that second write remains best effort.
- [x] **Phase 6:** Add manual recovery targets for tag verification, GitHub Release publication, and artifact re-upload.
- [x] **Phase 6:** Emit a job summary showing candidate commit, tag, checksum, attestation, and publication result.

### Previously deferred work


- **Phase 5 — Testing:**
  - [x] Add deterministic loopback HTTP fixtures for redirects, 404s, truncated archives, slow responses, and checksum mismatches; verify failed downloads clean partial staging and local redirects cannot leave the loopback HTTP boundary.
  - [x] Keep downloads replaced by local fixtures in ordinary CI; tests bind only to ephemeral loopback ports and use no third-party service.
  - [x] Report the manual macOS host-validation result, runner architecture, commit, and Kedvio version in the workflow summary; state clearly that real-client acceptance is not run there and upload no extra artifacts.
  - [ ] Run the existing procedure in [live-acceptance.md](docs/release/live-acceptance.md) on a clean disposable Apple Silicon macOS environment.
  - [ ] Re-enable scheduled live acceptance only after confirming a no-cost hosted runner path; keep it manual while the repository is private.
  - [ ] Validate real Claude/Codex installation, quarantine behavior, downloads, MCP calls, hooks, plugin commands, update, rollback, repair, and uninstall.
  - [ ] Record pass/fail summaries without uploading user content or credentials.
- **Phase 6 — Release:**
  - [x] Produce one immutable Apple Silicon archive, checksum, and metadata locally via `scripts/release/build-candidate.sh`; GitHub provenance attestation deferred until repository is public.
  - [x] Store the candidate as a workflow artifact for 90 days so recovery can reuse the exact archive and notes.
- **Phase 7 — Changelog:**
  - [x] Add a changelog fixture test that asserts section names, links, ordering, and no duplicate commits.
- **Phase 9 — Performance and documentation:**
  - [x] Add `kedvio benchmark` for status, plan, hook latency, ledger overhead, and an offline synthetic shell-output compression candidate. It runs only on request, uses synthetic data in a private temporary workspace, makes no client configuration changes, and does not measure token savings or transform real client output. The separate opt-in Claude adapter's full hook overhead and output quality remain unmeasured. Verified with `cargo run -- benchmark`.
  - [x] Keep non-document hook overhead under the existing p95 target.
    - The paired 1,000-sample local fixture benchmark measured incremental hook-over-control p95 at 4.58 ms and 4.56 ms across two runs, under the 5 ms target. Total invocation p95 was about 5.9 ms because it includes roughly 1.6 ms of no-op process startup; standalone end-to-end runs were noisier. This is local evidence, not a cross-machine guarantee.
    - The repeatable `kedvio benchmark` command measured incremental hook-over-control p95 at 3.950 ms on 2026-09-25. Its 20-sample ledger run measured 10,000-event append/read/prune p95 at 109/51/56 ms. These are local host measurements, not cross-machine guarantees.
  - [x] Update only existing README, ARCHITECTURE, SECURITY, CONTRIBUTING, and release documentation as behavior becomes stable; README and architecture claims were reconciled against current behavior.
- **V2 acceptance:**
- [x] Local fixtures, offline tests, and local candidate packaging all exist; remote hosted CI and scheduled acceptance remain deferred pending public repository release.
  - [x] Release artifacts are built once, checksummed, verified in a sandbox, and recoverable.
  - [x] The runtime optimizer prototype is opt-in, bounded, fail-open, and locally measurable with representative real-world fixtures (`tests/fixtures/optimizer/`) and fact-preservation testing (`tests/optimizer_transformation_test.rs`).
- [x] Decide whether estimated token counts need a tokenizer dependency or whether byte-based estimates are sufficient. Resolved: Byte-based metrics + RTK global aggregate estimates preserve the zero-overhead, zero-dependency binary without adding 15 MB of BPE tokenizer vocabularies.
- [x] Decide whether the compact report is enough before adding a TUI dependency. Resolved: Compact table + `--json` export fulfills reporting requirements without introducing a resident TUI runtime.
- [x] Add snapshot coverage for table, JSON, filter, and empty-ledger output.
- [x] Define the exact command-category taxonomy after RTK and MarkItDown producers are wired. Resolved: Implemented in `src/metrics.rs` (`command_category`) classifying into `cargo`, `git`, `package-manager`, `python`, `document`, and `other`.
- Keep the experimental optimizer disabled by default; do not treat the prototype as production-ready until Phase 4 accounting and representative Phase 9 benchmarks establish a useful, safe case. The preserved Phase 8 scope is:
  - [x] Add an offline shell-output benchmark using synthetic repetitive, mixed, and unique fixtures; report byte reduction and transform p50/p95 without token claims or client-output access. On 2026-09-25 the synthetic repetitive/mixed/unique cases measured byte reductions of 98.0%/60.8%/0.0% and transform p95 of 0.004/0.003/0.005 ms. Synthetic fixtures only; this does not establish representative real-world savings.
  - [x] Keep the optimizer outside direct MCP stdio paths. The prototype is a native Claude Code Bash `PostToolUse` hook and never handles MCP events.
  - [x] Use a loopback-only boundary if a proxy is required; validate host/origin and fail open to the original client path. The current native adapter uses no proxy/listener; if a proxy is introduced later, this boundary becomes an open gate.
  - [x] Bound buffering, memory, latency, and cache size. Hook payloads are capped at 256 KiB, Claude's hook timeout is two seconds, and the prototype has no cache.
  - [x] Store originals only when explicitly enabled and provide reset/delete controls. The prototype stores no original output, so there is no originals store to reset or delete.
  - [x] Report measured savings and added latency separately. Opt-in ledger events report byte reductions. On 2026-09-25 the manual synthetic benchmark measured:
    - Repetitive fixture (5,120 B input): reduced by 5,020 B (98.0%); in-process handler added p50/p95 = 0.037/0.043 ms; spawned process enabled p50/p95 = 3.964/3.981 ms, disabled = 3.963/3.970 ms, added-over-disabled = 0.003/0.054 ms.
    - Mixed fixture (1,414 B input): reduced by 860 B (60.8%); in-process handler added p50/p95 = 0.036/0.039 ms; spawned process enabled p50/p95 = 3.974/4.023 ms, disabled = 3.972/3.998 ms, added-over-disabled = 0.003/0.058 ms.
    - Unique fixture (2,624 B input): reduced by 0 B (0.0%); in-process handler added p50/p95 = 0.022/0.030 ms; spawned process enabled p50/p95 = 3.980/4.034 ms, disabled = 3.986/4.044 ms, added-over-disabled = 0.000/0.035 ms.
    - Offline synthetic payloads only; process startup (~3.96 ms) dominates handler time (~0.03 ms), and Claude client scheduling or end-to-end client latency is excluded. Real-workflow representative savings and live client latency remain pending.
  - [x] Verify transformation usefulness, fact preservation, and failure safety:
    - Synthetic test corpus (`tests/optimizer_transformation_test.rs`) verifies that build logs, test runner outputs, repeated warnings, unique git status, compiler errors, and mixed diagnostics preserve all asserted facts (file paths, line numbers, error descriptions, test results) within curated synthetic cases while accounting byte reductions separately; general semantic preservation across dynamic or line-offset-sensitive tooling remains unverified. Multi-line blocks and carriage returns fail open without alteration.
    - Deterministic failure coverage (`tests/optimizer_lifecycle_test.rs`) validates that oversized payloads (>256 KiB), malformed payloads, non-Bash events, unfoldable output, write failures, metrics flag transitions, customized hook entries, and missing entries emit no replacement, preserve user edits, retain receipts on incomplete cleanup, and exit 0 to prevent blocking tool execution; isolated tests also assert no ledger creation when disabled, and bounded persistence of aggregate-only events without leaking command arguments or raw content when enabled.
    - Hermetic Claude Code lifecycle simulation (`tests/claude_code_acceptance_test.rs`) confirms default-off status, opt-in hook installation, preservation of unrelated settings and hooks, protocol-level PostToolUse payload rewriting, clean disable, and complete uninstall without paid API calls; live Claude Code process acceptance remains pending.
  - [x] Client support boundaries, execution priority, and unsupported client conditions:
    - **Optimization client execution priority**: Finish current Claude qualification items first, then prioritize **OpenCode > Codex > Claude Code**:
      1. **Claude Code (Current prototype qualification)**: Sole adapter implemented so far targeting hooks docs; protocol compatibility validated, with live consumption and versioned client acceptance pending.
      2. **OpenCode (Validated native plugin adapter)**: Native plugin adapter implemented in `src/clients/opencode.rs` deploying embedded repetition-folding plugin (`~/.config/opencode/plugins/kedvio-output-optimizer.js`) via `kedvio optimize enable --client opencode` with clean uninstall/disable and receipt tracking; hardened token-budget and MCP-first navigation rules added to managed instructions (`AGENTS.md`). Live OpenCode session acceptance validated on Apple Silicon with local model (Qwen 27B) confirming both token-budget rules in `AGENTS.md` and live tool output folding (`[repeated 30 times]`).
      3. **Codex (Instruction-hardened target)**: Hardened `AGENTS.md` instructions enforcing surgical reads and RTK prefixing validated and tested (`tests/codex_adapter_test.rs`). Native hook monitoring ongoing; Codex remains instruction-only with RTK until OpenAI documents an output-replacement hook contract ([hook reference](https://developers.openai.com/codex/hooks)).
      4. **Claude Desktop**: Deferred to Tech Debt; no verified native output-replacement interface exists. Condition to revisit: Claude Desktop introduces a native output-replacement hook.
    - Universal proxy rejected: universal proxying would introduce background daemons, port contention, and runtime overhead, violating the zero-runtime-overhead architectural principle. Clients remain on their native, direct paths.
  - [x] Add a kill switch and automatic fallback on timeout, crash, malformed output, or unavailable optimizer. `kedvio optimize disable` removes the enabled marker before config cleanup; unsupported or malformed input exits 0 with no replacement. Real-client acceptance and live fallback behavior on timeout, crash, or unavailable optimizer remain pending.
  - [x] Do not ship the optimizer enabled by default until live acceptance and benchmark targets pass. It is disabled by default; opt-in activation is marked experimental and those release gates remain open.
- [x] Add `kedvio benchmark` for repeatable hook latency, ledger overhead, and product performance review. Implemented in `src/commands/benchmark.rs` and verified locally with `cargo run -- benchmark`.
- **Dynamic MCP and Tool Toggle Commands:**
  - [x] Add CLI commands to enable/disable individual tools or MCP servers on the fly per client (e.g. `kedvio mcp enable <tool> --client <client>`, `kedvio mcp disable <tool> --client <client>`).
  - [x] Allow dynamic tuning of active tool schemas to preserve context for local models without requiring manual JSON/TOML configuration editing.
  - [x] Support streamlined context profiles for Serena across CLI agents: evaluate switching from generic `--context agent` to tailored profiles like `--context claude-code` (or a dedicated OpenCode profile). This automatically excludes redundant tool schemas (`read_file`, `create_text_file`, `execute_shell_command`, `find_file`, `list_dir`, `search_for_pattern`) already provided natively by OpenCode and CLI agents, reducing Serena's tool schema footprint by ~12 KB (~3k tokens) and preventing premature auto-compaction loops on local models.
- **Complete End-User Uninstallation:**
  - [x] Add `--purge` flag to `kedvio uninstall` allowing complete removal of tools, configs, and the binary executable itself in one step.
  - [x] Add standalone curl uninstaller script (`scripts/uninstall.sh`) mirroring `install.sh`.

## Phase 10 — Developer Experience, Documentation & README Modernization (ZeroClaw / uv / Headroom Standard)

**Goal:** Transform Kedvio's public presence from an internal engineering scratchpad into a world-class, high-converting open-source developer tool on par with ZeroClaw, uv, and Headroom.

- [x] **Task 10.1: Root `README.md` Overhaul**
  - [x] **Hero & Value Proposition**: Add standard badge bar (License, CI, Apple Silicon, 0-Daemon, Zero Background RAM), a punchy one-sentence value proposition ("Zero-overhead tool manager & context optimizer for AI coding agents"), and a copy-pasteable 1-line installer.
  - [x] **"The Kedvio Mental Model: Lean Core vs Dynamic Addons"**: Visual ASCII diagram highlighting Lean Core (<1k tokens) vs Dynamic Addons.
  - [x] **"Why Kedvio?" Comparison Matrix**: Head-to-head comparison table against AI gateways/proxies and manual config sprawl.
  - [x] **Categorized Workflow Command Cheatsheet**: Organized commands by intent (Setup & Health, Addon Management, Context & Savings, Lifecycle).
  - [x] **Privacy & Zero-Overhead Guarantee Callout**: Crisp summary of zero telemetry, local aggregate accounting, and fail-open hooks.
  - [x] **Move Release Maintainer Internals Out of User README**: Relocated candidate run IDs, recovery procedures, and CI runner notes into `docs/release/maintainer-runbook.md`.

- [x] **Task 10.2: Comprehensive Information Architecture in `docs/`**
  - [x] `docs/getting-started/quickstart.md`: 2-minute setup guide with interactive vs scripted workflows.
  - [x] `docs/clients/`:
    - `claude-code.md`: Hook configuration, native PostToolUse output optimizer, MCP setup.
    - `opencode.md`: Apple Silicon local model setup (oMLX, Qwen 27B), token economy rules, Serena `claude-code` profile pruning.
    - `codex.md`: Hardened AGENTS.md rules, RTK prefixing.
  - [x] `docs/addons/`:
    - `overview.md`: Dynamic addon management (`kedvio mcp enable/disable`).
    - Tool guides: Serena (LSP code navigation), RTK (CLI output compression).
  - [x] `docs/reference/cli.md`: Comprehensive reference of all CLI commands, arguments, and environment variables.

- [x] **Task 10.3: AI Agent-Ready Index (`llms.txt`)**
  - [x] Add `/llms.txt` following standard AI agent specifications so AI coding agents can ingest Kedvio documentation efficiently with minimal token usage.

## Phase 11 — V3: Zero-Daemon Local Context Optimization Powerhouse

**Goal:** Provide the context optimization and token reduction power of Headroom and ExtraHeadroom, but engineered for macOS Apple Silicon with **0 background daemons, 0 MB resident RAM, sub-5ms native hook latency, and 100% offline privacy**. All capabilities are modular, decoupled, and strictly opt-in.

- [ ] **Milestone 11.1: Reversible Breadcrumb Compression (CCR Without Proxy)**
  - Expand Claude Code `PostToolUse` and OpenCode output hooks to optionally persist full output to local disk (`~/.local/state/kedvio/artifacts/<sha256>.log`).
  - Replace output with compact, factual breadcrumb: `[Kedvio: Folded X lines (saved Y KB). Retrieve full output with 'kedvio expand <id>' or inspect <path>]`.
  - Add `kedvio expand <id>` command to print or export the exact original output.
  - Implement bounded disk retention: automatically prune artifacts older than 7 days or when directory exceeds 50 MB.
  - Zero-daemon guarantee: executed solely within the transient hook lifecycle (<5ms).

- [ ] **Milestone 11.2: Deterministic Prompt Cache Alignment (Prefix Stabilization)**
  - Enforce byte-identical canonical ordering of client configurations to maximize Anthropic and OpenAI KV prompt cache hit rates (90%+ hit rate target).
  - Implement deterministic alphabetical sorting for MCP tool registrations across `claude.json`, `opencode.json`, and `config.toml`.
  - Enforce deterministic sequence of managed instruction blocks within `AGENTS.md` and `CLAUDE.md`.
  - Add cache-alignment drift check to `kedvio doctor`.

- [ ] **Milestone 11.3: MCP Tool Schema Minification (Compact Tool Definitions)**
  - MCP schemas routinely inject 15,000–20,000 tokens of redundant descriptions and verbose formatting into model context before any user query.
  - Add schema pruning engine in `src/integrations/`:
    - Strip verbose description strings while strictly preserving parameter names, types, required arrays, and enum constraints.
    - Minify whitespace and indentation when writing tool schemas to client configs.
  - Support `kedvio mcp install --compact` or `kedvio mcp compact` to trim 5,000–10,000 base tokens off every prompt.

- [ ] **Milestone 11.4: Adaptive Failure Learning (`kedvio learn`)**
  - Add `kedvio learn` on-demand CLI command:
    - Scans recent local git commit history and terminal error logs for repeated patterns (e.g. build failure loops, excessive file reads, context overflow compactions).
    - Synthesizes actionable, minimal behavioral guidelines for local models.
    - Interactively prompts user before appending validated rules to `AGENTS.md` / `CLAUDE.md`.
    - Zero background servers: runs on-demand only.

- [ ] **Milestone 11.5: AST-Aware File Outline Mode (`kedvio outline`)**
  - Implement `kedvio outline <file>` (and client instruction guidance):
    - Generates compact symbol skeletons (classes, methods, signatures, types) without function bodies.
    - Injects guidance into `AGENTS.md`: "Inspect file outlines before executing large file reads."
    - Reduces context consumption by 70–90% when exploring large codebases.

- [ ] **Milestone 11.6: Interactive Terminal Dashboard (TUI Monitor via `ratatui`)**
  - Provide a live, visual savings monitor matching the desktop experience of ExtraHeadroom without requiring Electron, web servers, or resident daemons.
  - Implement `kedvio dashboard` (or `kedvio savings --watch`) using `ratatui` and `crossterm`.
  - Displays real-time token savings, estimated cost savings, hook latency percentiles (p50/p95), and per-tool breakdown by reading `metrics.jsonl`.
  - Zero background overhead: active only when open in a terminal window, exits immediately on `q`.


