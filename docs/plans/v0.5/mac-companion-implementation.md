# Optional Mac companion and context evidence implementation plan

Status: this plan records the earlier passive-companion delivery. The user has since approved a native dashboard/integration-manager direction with an optional UI over the independent core. The [revised written design](mac-companion-design.md) awaits review; this plan must be reconciled before implementing its new installation and management boundaries. Earlier design and execution approved on 2026-11-02; implementation candidate built and tested. Comparative controls and targeted research have recorded results; core native flows were exercised after recovering automation; accessibility, appearance and system qualification remain pending. See [acceptance](../../evaluations/mac-companion/native-acceptance.md). This is one delivery, not another planning-only PR.

**Execution:** Native execution in this chat, task by task, with coherent commits and a final independent review. Read this plan and the approved design before implementation.

**Goal:** Deliver an optional native workspace/reporting workflow and reproducible evidence for context quality and targeted compaction decisions.

**Architecture:** SwiftUI/AppKit views consume qualified CLI reports through a bounded process runner. Workspace artifacts stay in private staging until explicit copy/export. Comparative and parser/codec experiments remain isolated research tooling and cannot change production defaults.

**Tech stack:** Swift system frameworks for the app; existing Rust CLI and isolated Rust/Python evaluation tooling. No Node app project or new production parser/codec dependency.

**Spec:** [App design (now revised for review)](mac-companion-design.md), [report contract](mac-companion-readiness.md), [comparison](../../evaluations/mac-companion/competitive-review.md), [prior evaluation decisions](../../evaluations/pack-compaction/decisions.md).

**Execution adjustments:** The existing checkout preference was preserved on `codex/mac-companion`. The skill's task workspace scripts were absent, so progress was recorded explicitly. The installed CLT SDK has no XCTest/Swift Testing; `KEDVIO_TEST_CLI=<fresh-prefix>/bin/kedvio sh scripts/mac/test.sh` compiles the same model/services with enumerated checks instead of claiming a `swift test` pass. The app uses direct `swiftc` to avoid missing full-Xcode paths or the deprecated SwiftPM native backend. Reporting and packing were committed together as one working, tested app slice. Headroom/Aider/ExtraHeadroom remain different-workflow references rather than invented bundler scores. Research adoption gates that remain unqualified are closed as no-adoption decisions, not marked passed.

## Global constraints

- App is opt-in: separately built/launched, no automatic startup, CLI installation unchanged, no consent enabled by opening it.
- Proposed deployment target is macOS 14+ Apple Silicon; this newer Mac alone cannot qualify minimum-OS support.
- Reports: 10 seconds each, 2 MiB stdout; diagnostics: 30 seconds, 2 MiB stdout; stderr: 32 KiB. Pack: 60 seconds, 2 MiB artifact. Shutdown grace: two seconds, proven-owned jobs only.
- Initial pack selection: XML, editable positive 32,000 estimated tokens; redaction enabled. Estimates are not exact tokenizer guarantees.
- No provider credentials, private transcript reads, proxy, daemon, auto-ingestion or background benchmark/model requests.
- Preserve original-format production data and lexical defaults. AST/TOON adoption, default promotion and additional languages require separate evidence-backed decisions.
- No manual version/CHANGELOG edits, release dispatch or public distribution. One delivery PR with multiple coherent commits; no new IDE qualification.

## Review focus

1. A wide integer, null or unknown schema must not become plausible zero usage (task 2).
2. A noisy, hanging or obsolete process result must not block the UI or overwrite a newer job (task 2).
3. Cancellation or export failure must preserve an existing destination, including hostile paths (task 3).
4. A smaller context output must not count as a win when required declarations/data are missing (tasks 1 and 4).
5. Empty first launch must remain useful without consent, private logs or an inherited provider credential (tasks 2 and 5).

## Task 1: Reproducible comparison controls and fixtures

**Files:** Create `tools/context-comparison/{README.md,run.py,test_run.py,manifest.json}` and `docs/evaluations/context-comparison/{method.md,results.json,verdict.md}`; reuse public synthetic fixtures from `docs/evaluations/pack-compaction/` by hash.

**Interfaces:** `run.py --manifest PATH --output PATH` emits schema-1 per-case records: tool/version/artifact hash, fixture hash, mode, status, resource measurements, retained/omitted required facts and complete-output token counts. Unavailable/unsupported measurements are null with a reason, never zero.

- [ ] Write failing comparator tests for changed types, omitted declarations, malformed outputs, unsupported modes and missing tools; source-formatting differences must not imply semantic equality without a defined comparator.
- [ ] Run `python3 -m unittest discover -s tools/context-comparison -p 'test_*.py'`; confirm those failures before implementing the runner.
- [ ] Freeze identical inputs and explicit full-source versus structural modes. Start executable comparisons with Kedvio and Repomix; include Aider map and Headroom offline processing only where pinned documented interfaces provide comparable tasks. ExtraHeadroom desktop remains a packaging/UX reference, not a fabricated bundler benchmark. Record unsupported comparisons honestly.
- [ ] Pin versions/artifacts and license/runtime requirements before installing competitor tools into disposable prefixes. Do not alter normal client configs or invoke paid/authenticated/model routes. Capture warm/cold policy, repetitions, median/range, wall time, peak RSS, complete runtime footprint and two named/versioned tokenizers. Separate tokenizer counts from the runtime estimator.
- [ ] Check task-specific goldens for declaration/signature retention, exact data values/types, redaction exclusions and relevant map dependencies. Publish omissions alongside savings; no single global winner score. Rerun tests and commit harness plus controls.

## Task 2: Native foundation and honest reporting

**Files:** Create `apps/kedvio-bar/Package.swift`, `Sources/KedvioBar/{App.swift,Models/Reports.swift,Services/CLIProcessRunner.swift,Services/ReportService.swift,Services/Preferences.swift,Views/OverviewView.swift,Views/SettingsView.swift}` and matching `Tests/KedvioBarTests/` files. Add `scripts/mac/build-app.sh` without changing ordinary CLI installation.

**Interfaces:** `CLIProcessRunner.run(_ request: CLIRequest) async throws -> CLIResult` accepts an absolute executable, literal argument array, explicit root, output caps and deadline. `ReportService.refresh() async -> ReportSnapshot` preserves independent ordinary/cache results and collection freshness. `Reports.swift` owns typed decoding and display semantics; views never read private state.

- [ ] Add failing decoder tests for missing/zero/partial/consent-off/corrupt/unknown schemas, unsigned counts through UInt64.max, signed decimal estimates, extra optional fields and one-source failure. Add fake-child tests for stderr saturation, timeout, cancellation, replaced refresh and credential-free environment.
- [ ] Run `swift test --package-path apps/kedvio-bar`; observe failures, then implement the runner, validated legacy ordinary report and schema-1 cache decoders, preferences and single-generation refresh state. Qualify `doctor --json` before using it; never scrape human `status` output.
- [ ] Build the menu/popover, executable/root selection, manual-only option and optional 60-second report refresh paused during sleep. Show estimated reduction separately from observed covered cache-read share; explain source/coverage/assumptions and collection freshness. No live quota, causal billing or event timeline claims.
- [ ] Add manual diagnostics and safe terminal dashboard handoff tests, including quoted/newline/metacharacter paths. Terminal-owned interactive dashboards survive app quit; app-owned pending jobs do not. Rerun tests, build an isolated development app and commit this working reporting slice.

## Task 3: Complete workspace packing

**Files:** Create `Sources/KedvioBar/{Models/WorkspaceJob.swift,Services/WorkspacePackService.swift,Services/ArtifactStore.swift,Views/WorkspaceView.swift}` under the app and corresponding tests.

**Interfaces:** `WorkspacePackService.pack(_ request: PackRequest) async throws -> StagedArtifact` returns only a completed, bounded artifact owned by its job. `ArtifactStore.export(_ artifact: StagedArtifact, to destination: URL) throws` commits on the destination filesystem after explicit overwrite choice. Copy/export consumes the full artifact, never the bounded preview.

- [ ] Add failing tests for state/staging inside a selected workspace, symlinks, hostile paths, all formats, output overflow, deadline, budget failure, redaction and original JSON preservation. Cover cancel-before-commit, failure-during-replacement, completed commit, stale jobs and foreign-directory cleanup protection.
- [ ] Run Swift tests, then implement explicit workspace selection, private staging, CLI pack invocation, plain-text bounded preview, full copy and atomic export. No app-side data conversion or redaction-disable switch.
- [ ] Exercise empty-state packing without metrics consent. Validate full artifact content versus preview, file permissions, discarded-stage cleanup and destination preservation. Rerun tests and commit the complete packing workflow.

## Task 4: Close specific AST/TOON evidence gaps

**Files:** Extend `tools/pack-evaluation/` and add `docs/evaluations/pack-compaction/followup/{manifest.json,results.json,decisions.md}`. Preserve historical evidence unchanged.

**Interfaces:** New experiments emit independent fidelity, eligibility, complete-envelope tokens and resource results keyed by fixture hash and candidate version. Research outputs never feed the app or production pack automatically.

- [ ] Add failing Rust nested/signature goldens for attributes/docs, trait/impl items, generics, macros, malformed and already-redacted input. Extend the existing syntax research adapter and prove deterministic fallback before measuring it. Other source languages remain unqualified.
- [ ] Add independently checked TOON round trips for large homogeneous tables, escaped strings, null/bool/string distinctions, root shape, duplicate keys, numeric precision and member ordering. Reject unqualified cases. Compare complete encoding plus format/decoder instructions against original and minified JSON with both pinned tokenizers.
- [ ] Test malformed/fuzz-generated cases and publish eligibility/fallback totals. Measure integrated costs only using an isolated experimental executable; separate those results from production binary and microprobe costs. Document workload representativeness and any unperformed model reconstruction test.
- [ ] Record adopt-opt-in/defer/reject decisions with reasons and unpassed gates. Without full proof, retain defaults and no app switch. Any proposed product option requires its own concrete contract/review; evaluation failure is a valid completed outcome. Commit evidence and decisions.

## Task 5: Fresh Mac acceptance and delivery

**Files:** Add `tools/mac-companion-acceptance/` harness/fixtures, `docs/evaluations/mac-companion/native-acceptance.md` and app usage documentation; update PLAN/ROADMAP completion only from observed evidence.

- [ ] Test application state/process/export integration with synthetic reports and workspaces. Run all Swift tests and `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo doc --no-deps`; run both evaluation harness suites and repository content checks.
- [ ] Clean-install the candidate CLI into a new disposable prefix and the app with a separate development identity/preferences root. Record exact hashes/toolchains; do not reuse a normal installation or import private profiles.
- [ ] Exercise first launch, executable incompatibility, menu/popover, keyboard/VoiceOver, appearance/reduced motion, sleep/wake, diagnostics, dashboard handoff, packing/preview/copy/export and quit cleanup on this Mac. Report native tests not performed rather than infer them from unit tests.
- [ ] Measure idle/refresh memory, latency and installed footprint; compare only workloads actually exercised. Record minimum-OS, signing/notarization and published-artifact gates still open.
- [ ] Perform final independent review, resolve findings, commit acceptance/docs and create or update one delivery PR. Do not merge/release automatically. Park broader integrations as requested.

## Completion boundary

Completion means a tested optional app, repeatable comparison evidence, honest reporting, and explicit AST/TOON decisions. It does not mean every competitor feature is reproduced, a codec/parser is adopted, ten current trending projects were verified, or public distribution is authorized.

## Execution results

The comparison runner, optional native app, workspace workflow and research probes are implemented in separate commits in one delivery branch. The checklist above is the original test-first sequence, not a declaration that every qualification gate passed. Native checks use the documented standalone harness because this CLT SDK lacks XCTest/Swift Testing. Twenty-one check groups and the root Rust gates passed; independent review findings were reproduced and fixed. Core graphical paths were exercised on isolated test identities, and the user confirmed the Dashboard handoff. See the exact evidence and outstanding accessibility/system gates in [native acceptance](../../evaluations/mac-companion/native-acceptance.md). No production AST/TOON adoption, release, version change or public distribution is included.
