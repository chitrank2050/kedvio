# Kedvio task-oriented Mac app implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use executing-plans to implement this plan task by task in the current branch. Preserve the user's existing inline execution preference; perform one independent review of the completed implementation before merge consideration.

**Goal:** Deliver the approved native control center with reversible CLI connection, app-first installation, continuous setup and task-oriented access to CLI capabilities.

**Architecture:** Keep Rust as the single operation/state owner and SwiftUI/AppKit as the presentation layer. Extend versioned queries and reviewed requests where CLI functionality lacks an app contract; never parse terminal prose or duplicate config writers. Replace navigation and journeys while retaining proven process, artifact, lock and recovery services.

**Tech stack:** Existing Rust dependencies, SwiftUI/AppKit, Foundation, native Command Line Tools test harness. No web runtime, Node product dependencies, font downloads or new detached process.

**Spec:** [Approved product specification](mac-app-product-spec.md), approved by the user November 10, 2026. This plan supersedes conflicting steps in the historical companion implementation plan; prior acceptance evidence describes only its recorded artifacts.

## Global constraints

- Stay on `feat/mac-companion` and in PR #31. Multiple meaningful implementation commits, no planning-only PR, merge, tag, release, manual CHANGELOG edit or public distribution.
- CLI releases remain independent; app-release coverage and signing/notarization gates do not silently become CLI-release gates.
- Four primary destinations: Home, Tools, Context, Settings. Panel target 620 points wide, maximum 640 high, 16-point screen clearance; below 520 available points use a two-by-two destination grid. Focused windows prefer 900-by-640, minimum 720-by-540.
- Use the spec's opaque neutral/indigo palette, green success role, 4/8/12/16/20/24 spacing, page inset 20, row inset 16, row minimum 44 and control minimum 32. System appearance is default. Respect native accessibility settings.
- One shared selected core/state connection. Explicit candidate trust, no execution on discovery, no network on launch, no implicit consent or client mutation. Preserve configs and conversations.
- Use ClientAdapter and format-preserving Rust configuration helpers for every client change. Preserve authenticated plans, receipts, locks, backup, verify-after-write and cooperative cancellation.
- Fresh installed CLI prefix and fresh app/state profile on this Mac for each implemented acceptance slice; preserve a separate isolated preconfigured profile for CLI-first acceptance. Record exact build/version/path evidence.
- No unapproved feature deferral. An unavailable contract must be completed or explicitly reported as an app-release blocker, not replaced by a terminal launch or a fake button.

## Review focus

1. Failed or racing connection switch must preserve the last valid connection and never attach old reports to a new path/root (Task 1).
2. Mutable release metadata, redirects, cancellation and partial extraction must not execute unverified input or replace a working CLI (Task 2).
3. CLI-driven changes between review and apply, missing receipts and partial tool operations must preserve unrelated user configuration (Tasks 4–5).
4. Long paths, missing data, constrained screens and closing/reopening a review must preserve accessible actions and drafts (Tasks 3, 7–9).
5. GUI parity must not trigger transcript reads, guideline writes, cleanup or expensive benchmarks implicitly (Tasks 5–6, 8–9).

## File ownership and dependencies

- Connection: existing `Services/{CoreConnection,EngineCandidates,Preferences}.swift`; new `Services/ConnectionSelection.swift` and `Models/ConnectionSelection.swift`. AppModel commits validated snapshots, not draft paths.
- Release installation: new `src/management/releases.rs`, private `release_install.rs`; existing download, bootstrap, plan/apply and CLI parsing. Swift release DTO/service and setup connection view consume the resulting contract.
- Capability APIs: new `src/management/{query,tools,measurement_settings,artifact_actions,workspace}.rs`; reuse catalog/runtime/adapters, metrics/artifact services and workspace command logic. Keep command formatting in command modules.
- Presentation: existing AppNavigation, MenuRoot, PanelNavigation, Components/DesignTokens; task-specific Home/Tools/Context/Settings views. Split the 555-line AppModel by task coordinator responsibility where these additions would otherwise enlarge it.
- Native queries: new `Services/CoreQueryService.swift`, `Models/CoreQueries.swift`; keep content-bearing workspace replies separate from content-free inspection/metrics DTOs.
- Tests: Rust integration fixtures beside existing management/download/bootstrap tests; native test classes registered in `Tests/KedvioBarTests/CheckMain.swift`.
- Completion record: `docs/evaluations/mac-companion/mac-app-coverage.md` and one dated native acceptance record. Update the app README with actual shipped flows, not promised completion.

Dependencies: Task 1 and Task 2 establish connection/bootstrap; Task 3 establishes the shared native shell. Tasks 4–6 establish missing Rust capabilities. Task 7 completes first-run and tool journeys; Tasks 8–9 complete context/preferences. Task 10 verifies one final artifact and closes coverage. These are commits within one delivery, not separate product/planning PRs.

## Task 1: Transactional CLI connection and root selection

**Files:** Modify `apps/kedvio-bar/Sources/KedvioBar/Services/{CoreConnection,EngineCandidates,Preferences,AppModel}.swift`, `Views/SettingsView.swift`; create `Models/ConnectionSelection.swift`, `Services/ConnectionSelection.swift`, `Tests/KedvioBarTests/ConnectionSelectionTests.swift`; register tests in CheckMain.

**Interfaces:** `ConnectionCandidate { executable: URL, root: URL }`; `ConnectionSnapshot { candidate: ConnectionCandidate, inspection: CoreInspection }`; `ConnectionSelection.validate(_ candidate: ConnectionCandidate, home: URL?) async throws -> ConnectionSnapshot`. `AppModel.selectConnection(_ candidate: ConnectionCandidate) async` validates off to the side, then commits preferences and invalidates/reloads reports in one main-actor generation change. `ConnectionRoot.resolve(saved: String?, environment: [String:String], home: URL) throws -> URL` implements saved root, actual absolute process `KEDVIO_ROOT`, then documented macOS default; invalid explicit roots are errors, not silent fallback.

- [ ] Write `testInvalidSwitchPreservesConnection`, `testConcurrentSwitchDiscardsOlderReply`, `testRootPrecedence`, `testDiscoveryNeverExecutesCandidates`, and `testBusySwitchIsDeferred`. Use separate synthetic CLI scripts and files to prove no unselected candidate ran. Assert `checkEqual(preferences.executable, original.path)`, `checkEqual(preferences.root, originalRoot.path)` after rejection and `checkEqual(model.inspection.value?.root, committed.root.path)` after racing responses.
- [ ] Run `KEDVIO_TEST_CLI=<fresh installed binary> sh scripts/mac/test.sh`; observe the invalid-switch/root tests fail against current eager preference updates.
- [ ] Implement the interfaces; move drafts out of `@Published executable/root` setters. Keep prior reports clearly stale while validating; keep custom-root selection separate and accessible when CLI is missing. Preserve prior compatible-schema support; missing optional capabilities disable only their tasks.
- [ ] Run native checks; expected zero failures. Installed acceptance: choose valid, invalid and incompatible synthetic candidates, custom root and return to original; verify original state/config hashes unchanged.
- [ ] Commit `feat(mac): validate CLI connections before switching` with tests and exact acceptance notes.

## Task 2: Official-release download and durable installation

**Files:** Create `src/management/{releases,release_install}.rs`, `tests/core_release_install_test.rs`; modify `src/management/{mod,models,plan,apply,bootstrap,error}.rs`, `src/{cli.rs,commands/manage.rs}`, relevant download helpers, and existing bootstrap tests. Create native `Models/CoreRelease.swift`, `Services/CoreReleaseService.swift`, corresponding native tests and CheckMain registration.

**Interfaces:** `ReleaseSelection { id: String, version: String, target: String, archive_sha256: String, archive_bytes: Option<u64>, destination: PathBuf, expires_at: u64 }`; `releases::resolve(paths: &KedvioPaths, home: &Path) -> Result<ReleaseSelection, KedvioError>`. New explicit `kedvio manage release --json` resolves the official non-draft stable release and writes a private expiring selection, not a client config. New `ManagementRequest::InstallRelease { selection_id: String }` produces the existing PlanPreview and OperationResult contracts. Swift `CoreReleaseService.resolve() async throws -> CoreRelease` and `ManagementService.planReleaseInstallation(selectionID: String) async throws -> ManagementPreview` use the trusted bundled bootstrap executable until a durable compatible core exists.

- [ ] Write `release_metadata_is_explicit_and_pinned`, `release_install_preserves_old_binary_on_failure`, `release_rejects_unsafe_inputs`, `release_cancel_cleans_stage` and `release_bootstrap_does_not_require_selected_core`. Assert `assert_eq!(read(old_binary), before)` on each failure and no execution marker for rejected data. Fixtures cover metadata mutation, digest mismatch, ambiguous checksum entries, wrong target, missing asset, 404/private release, traversal, symlinks, oversize and stalled reads.
- [ ] Run `rtk cargo test --test core_release_install_test`; first observe missing release action/contract failures. Add native decode tests for null size and unavailable release without enabling Install.
- [ ] Implement official repository resolution using existing release naming: `kedvio-aarch64-apple-darwin.tar.gz` plus `.sha256`. Never use the arbitrary user-supplied URL as a source. Bound metadata to 1 MiB, checksum text to 64 KiB, archive to 100 MiB, extracted executable to 256 MiB, metadata timeout to 15 seconds and download to 300 seconds. Maximum five redirects, HTTPS and the explicit GitHub API/release/asset host allowlist; loopback fixture source is test-only, not an installed-user override. Pin tag, target and digest in the authenticated selection for 15 minutes; selection lookup must be root/home-bound. Resolve failures offer retry, existing CLI or explicitly labeled bundled fallback.
- [ ] Add a private verified-release bootstrap source distinct from the public running-seed path. Download/extract into private staging without holding the mutation lock during network waits; rehash and revalidate ownership/preconditions under the lock before atomic replacement. Require the expected regular executable; discard at most one bounded AppleDouble entry and one bounded native timestamp/provenance PAX header (64 KiB each), reject path/link/size overrides and every other entry, validate target header, then inspect the installed verified executable. Preserve or restore old binary/receipt if post-install inspection fails. Do not weaken existing install-core self-seed validation or overwrite unmanaged/Homebrew executables. Network installation cancellation is cooperative; stage checks prevent commit after a precommit cancel.
- [ ] Run release/bootstrap/download/management tests and native checks; expected zero failures. Installed acceptance first uses labeled loopback fixtures, then an accessible checksum-verified official release when available. Fixture success does not close the real-download release gate. Commit `feat(core): install verified CLI releases through reviewed plans` with DTOs/tests/evidence.

## Task 3: Four-destination native shell and shared presentation

**Files:** Modify `Models/AppNavigation.swift`, `Views/{MenuRootView,PanelNavigationView,MenuSummaryView,Components,DesignTokens,MainView}.swift`, `App.swift`; create `Views/{HomeView,ContextView}.swift`, `Tests/KedvioBarTests/AppRoutingTests.swift` and registration. Existing IntegrationsView becomes content under Tools; Diagnostics and Measurements become nested routes.

**Interfaces:** `AppDestination: String, CaseIterable { home, tools, context, settings }`; `AppTask { diagnostics, measurements, pack, outline, map, expand, learn, benchmark }`; `AppRoute { destination: AppDestination, task: AppTask?, client: String? }`. `AppNavigation.request(_ route: AppRoute, reviewActive: Bool) -> Bool` retains pending-route behavior. `PanelGeometry.resolve(visibleWidth: CGFloat, visibleHeight: CGFloat) -> CGSize` clamps 620-by-640 target with 16-point clearance; `navigationUsesGrid(availableWidth: CGFloat) -> Bool` is true below 520. Retain one focused window per context task and app-owned drafts/scroll identity.

- [ ] Write `testFourPrimaryDestinations`, `testNestedRouteReturn`, `testReviewBlocksUnrelatedMutationRoute`, `testPanelGeometryOnConstrainedScreens` and `testTaskWindowsAreRetained`. Assert `checkEqual(AppDestination.allCases.count, 4)`, threshold behavior at 519/520 and no separate Home window on launch.
- [ ] Run native checks, observe old six-destination and geometry behavior fail.
- [ ] Implement the horizontal labeled strip and compact grid, stable header and contextual Back route. Apply the spec's typography/spacing/palette to shared components; reserve material for chrome. Remove mandatory decorative icon tiles from ordinary rows. Home priority is recovery, connection, integration attention, initial setup, healthy; metrics only appear when consent/data support useful content.
- [ ] Run native checks and render a fresh installed specimen early in Light/Dark at target and constrained screen bounds. Verify no clipping, min-size label shrinking or inaccessible footer; do not defer all visual review to Task 10. Test dismissal/reopen retains route and unsubmitted input.
- [ ] Commit `feat(mac): organize the panel around four user destinations` with tests and initial native evidence.

## Task 4: Structured tool catalog and reviewed lifecycle

**Files:** Create `src/management/{query,tools}.rs`, `tests/management_tools_test.rs`; modify management module/inspection/plan/apply/error, CLI/manage dispatch and reusable `src/commands/{tools,update,repair,rollback,uninstall}.rs` services where needed. Create native `Models/CoreQueries.swift`, `Services/CoreQueryService.swift`, query fixture tests and registration.

**Interfaces:** `QueryRequest::Tools`; `QueryEnvelope { schema: u32, kind: String, root: PathBuf, executable: PathBuf, data: serde_json::Value }`, schema 1, bounded serialized replies to 2 MiB. `query::run(paths: &KedvioPaths, home: &Path, request: QueryRequest) -> Result<QueryEnvelope, KedvioError>`. CLI `kedvio manage query --kind tools --json`; the `ToolsSnapshot { tools: Vec<ToolSnapshot> }` payload includes stable ID, catalog version, installed/current/retained versions, ownership, per-client configuration and exact supported action tags with unavailability reasons. Native `CoreQueryService.tools() async throws -> ToolsSnapshot` checks envelope kind, selected root/executable and schema before decoding. Add typed `ManagementRequest::{InstallTool,UpdateTool,RepairTool,RollbackTool,RemoveTool}` with validated `tool_id: String`, explicit `clients: Vec<ManagedClient>`; native plugin install/update/repair/removal additionally accept `client_executable: Option<PathBuf>` for a fingerprinted client command. Native plugin reviews select one client at a time; remove those registrations individually before bulk removal. Shared tool Update/Rollback reviews select all clients recorded across retained receipts. `RemoveAllManaged { clients: Vec<ManagedClient> }` is a distinct advanced reviewed request, never inferred from missing selection; it preserves data unless a separate data-removal request was reviewed. Queries accept `--kind` plus explicit `--path`, `--workspace`, `--max-tokens`, `--artifact-id`, `--target` and `--commit-count` fields as applicable; reject unused fields. For mutations, extend the existing `plan --action` grammar with matching typed fields, never serialized replacement effects; keep `apply` ID-only.

- [ ] Write tests `tools_query_is_passive`, `tool_update_is_pinned_at_review`, `rollback_requires_retained_owned_version`, `tool_removal_preserves_manual_entries`, `tool_operation_detects_config_race` and `partial_tool_operation_retains_recovery_receipt`. Assert config bytes unchanged for query/cancel/stale plans and unrelated client registrations unchanged after selected removal.
- [ ] Run `rtk cargo test --test management_tools_test`; observe missing query/action failures.
- [ ] Implement shared Rust service functions rather than invoking printing command handlers. Reuse ClientAdapter, install ledger, backups and version stores; bind target versions/config fingerprints in private review records. Do not equate runtime install completion with all-client configuration success. Expose unsupported per-tool actions with reasons. Avoid nested lock acquisition by sharing locked inner operations.
- [ ] Run management/tool lifecycle and existing update/repair/rollback/uninstall tests plus native query decode tests; expected zero failures. Check malformed IDs, duplicate clients, foreign receipt, external edits and cancelled network work.
- [ ] Commit `feat(core): expose reviewed tool lifecycle for native clients` with contract fixtures. Add capability actions to inspection only after implementation/tests pass.

## Task 5: Consent, measurement and artifact management contracts

**Files:** Create `src/management/{measurement_settings,artifact_actions}.rs`, `tests/management_data_settings_test.rs`; modify query/plan/apply/models/CLI and existing metrics/artifact services. Extend native CoreQueries and Management DTOs plus fixture tests.

**Interfaces:** QueryRequest gains `MeasurementSettings`, `Storage`, `Artifact { id: String }`. Content-free settings report retains independent output/Claude/Codex consent, history choice, source root, coverage and bounded errors. Storage reports counts/bytes/default retention, not file contents. Management requests: `SetOutputRecording { enabled: bool }`, `EnableTranscriptAccounting { client, source_root, history }`, `DisableTranscriptAccounting { client }`, `RefreshTranscriptAccounting { client, source_root }`, `ResetMeasurements { target, include_rtk: bool }`, `PruneMeasurements { before: String }`, `PruneArtifacts { days: u64, max_mb: u64 }`. Target is an enum for output/Claude/Codex; RTK reset is only valid for output and requires separately described effects. Artifact query requires a valid exact ID or unambiguous supported prefix and bounds returned content to 1 MiB with an explicit oversized-result error.

- [ ] Write tests for no transcript reads on query/launch, explicit history baseline/include-existing semantics, disabled consent refusing refresh, root mismatch, reset preserving consent/source logs, RTK opt-in scope, cleanup cancellation and missing/ambiguous artifact IDs. Assert source file hashes unchanged and transcript-parser invocation count zero before explicit Refresh.
- [ ] Run `rtk cargo test --test management_data_settings_test`; observe missing action/query failures.
- [ ] Implement operations using existing metrics locks/storage; collection consent is not a general integration toggle. Publish removal counts/scope in reviews, never raw logs in metrics/inspection receipts. Capture exact cleanup candidates at review and preserve newly created/replaced entries or demand a refreshed review. Retention controls here configure an explicit cleanup action; do not imply a new automatic/background retention job.
- [ ] Run existing metrics/transcript/artifact and new management tests; expected zero failures. Confirm cancellation, concurrent ledger writes, malformed timestamp and bounded input handling.
- [ ] Commit `feat(core): expose explicit measurement and storage controls` with contract fixtures and privacy notes.

## Task 6: Structured context, guideline analysis and benchmark jobs

**Files:** Create `src/management/workspace.rs`, `tests/management_workspace_test.rs`; modify query/plan/apply/CLI and extract reusable reporting from `src/commands/{pack,outline,map,learn,benchmark}.rs`; retain existing command output compatibility. Extend native content DTOs separately from inspection/metrics DTOs.

**Interfaces:** QueryRequest gains `Outline { path: PathBuf }`, `Map { workspace: PathBuf, max_tokens: usize }`, `LearnPreview { workspace: PathBuf, target: PathBuf, commit_count: usize }`, `Benchmark`. Outline/map return `WorkspaceResult { schema: u32, kind: String, content: String, estimated_tokens: Option<usize>, warnings: Vec<String> }`, bounded to 1 MiB content/2 MiB envelope. LearnPreview returns suggested rule IDs/text and a private snapshot ID. `ManagementRequest::ApplyLearnedRules { snapshot_id: String, rule_ids: Vec<String> }` verifies selected workspace, target identity/current content and generated rule snapshot before writing only the reviewed managed block. Benchmark returns named sample counts/timings and explicit unavailable results using its existing synthetic inputs.

- [ ] Write tests for outline/map documented heuristic behavior, no implicit cwd workspace, empty guideline analysis, target outside workspace, changed instruction file, zero writes before Apply, benchmark cancellation/timeout and no provider requests. Assert `assert_eq!(read(target), before)` after preview and after stale Apply; reject user-supplied arbitrary replacement text.
- [ ] Run `rtk cargo test --test management_workspace_test`; observe missing structured query/review failures.
- [ ] Implement workspace-explicit pure/service entry points. Existing learner git working-directory assumptions must become explicit `current_dir(workspace)` rather than changing the app/global cwd. Scope artifact input to disclosed selected state, bound artifact count to 20, commits to 200 and input aggregate to 8 MiB. Query timeout is 30 seconds for outline/map/learn and 120 seconds for benchmark; use existing child cancellation/process-group cleanup. Keep lexical outlines, conservative map edges and original-format fixture policy.
- [ ] Run workspace/learn/map/outline/benchmark tests; expected zero failures and unchanged ordinary CLI formats. Register native JSON fixture tests for missing schema, null data, oversized content and unavailable benchmark sections.
- [ ] Commit `feat(core): provide structured workspace task results` with tests and documented limits.

## Task 7: Continuous setup and usable Tools flows

**Files:** Modify native `Views/{FirstRunView,OnboardingView,IntegrationsView,ReadinessView,PlanReviewView,ManagementBanner}.swift`; create `Views/{CLIConnectionView,ToolsView,ToolDetailView}.swift`, task coordinator services for connection/setup/tools, native `SetupJourneyTests.swift` / `ToolJourneyTests.swift` and registration. Update AppModel delegation rather than adding another large set of view-owned job flags.

**Interfaces:** SetupSession steps become `connection, client, capabilities, review, result` with a persistent draft and explicit selected capability IDs. `CoreQueryService.tools() async throws -> ToolsSnapshot`; `ManagementService.plan(_ request: NativeManagementRequest) async throws -> ManagementPreview` replaces action-specific string construction with an exhaustive typed request while retaining old method adapters until callers migrate. All replies validate selected executable/root and generation before display/commit.

- [ ] Write native tests for app-first/bundled fallback, CLI-first skip of completed setup, unsupported capability reasons, installation returning directly to client choice, missing client CLI prerequisite, multiple selected capabilities as ordered individual reviewed operations, partial setup and safe return to Home. Assert `checkEqual(preferences.welcomeCompleted, false)` until a deliberate finish/skip; do not synthesize all-capability success from one receipt.
- [ ] Run native checks against the fresh installed candidate and observe old mechanism/connection flow failures.
- [ ] Implement connection screen actions exactly as spec, real download stages, cancellation/retry, choose existing executable/state and no download-on-launch. Tools uses compact client/capability lists, adjacent lifecycle actions and catalog discovery. Use one selected capability review at a time, clearly show remaining selected steps and preserve completed receipts; no invented all-or-nothing batch promise. Recovery shows exact partial results and next eligible action.
- [ ] Run native checks and installed synthetic setup journeys in both themes; verify keyboard-visible review/cancel/footer, panel dismissal continuity and preserved original connection on failure. Refresh from the isolated CLI and confirm the app reads the same changes.
- [ ] Commit `feat(mac): unify installation setup and tool management journeys` with native evidence. Update README to describe only verified new flows.

## Task 8: Context tools and focused work windows

**Files:** Modify ContextView, WorkspaceView, MainView/App window routing and WorkspacePackService; create `Services/ContextTaskCoordinator.swift`, `Views/{OutlineTaskView,MapTaskView,ArtifactTaskView,GuidelineTaskView}.swift`, `Tests/KedvioBarTests/ContextJourneyTests.swift` and registration. Reuse ArtifactStore and existing staged copy/export service.

**Interfaces:** `ContextTaskCoordinator.run(_ task: ContextTaskRequest, connection: CoreConnection) async`; ContextTaskRequest has explicit pack/file outline/workspace map/artifact ID/learn workspace+target fields. Results are generation-bound staged previews; export consumes a staged result, not a mutable path supplied by the view. Context route owns drafts; one retained task window per type.

- [ ] Write tests for no workspace required outside context tasks, file/folder dialog cancellation, zero/invalid budget disabling Pack, oversized query error, changed inputs invalidating previews, stale completion after connection switch, no automatic clipboard/export, existing export preservation and duplicate task-window requests.
- [ ] Run native checks and observe missing task routes/contracts fail.
- [ ] Implement panel task choices and focused previews. Display outline/map limitations near results; keep pack credential screening on, estimated-budget language and explicit preview before export. Artifact retrieval requests only an explicitly entered ID; Learn discloses commit/artifact access and shows selected rule review before Apply. Long paths wrap or offer selectable detail without pushing primary actions offscreen.
- [ ] Run installed synthetic pack/outline/map/artifact/learn tasks and existing export race/cancel checks; expected zero native failures, failed-budget destination preserved and no implicit writes.
- [ ] Commit `feat(mac): add focused context preparation workflows` with acceptance notes.

## Task 9: Settings, useful reports and contextual recovery

**Files:** Modify `Views/{SettingsView,OverviewView,DiagnosticsView,OperationHistoryView,ManagementBanner}.swift`; create `Views/{MeasurementSettingsView,StorageSettingsView,BenchmarkView}.swift`, `Services/SettingsCoordinator.swift`, `Tests/KedvioBarTests/SettingsJourneyTests.swift` and registration. Use HomeView for the approved top-level composition; remove obsolete duplicate presentation files only after references migrate.

**Interfaces:** CoreQueryService adds `measurementSettings() async throws -> MeasurementSettingsSnapshot`, `storage() async throws -> StorageSnapshot`, `artifact(id: String) async throws -> ArtifactSnapshot`, and `workspace(_ request: ContextTaskRequest) async throws -> WorkspaceResult` over the Task 4 query envelope; Tasks 5–6 define and serialize those payloads, with snapshot fields matching their specified report contents; SettingsCoordinator consumes Task 5 typed requests. Home derives readiness from inspection plus operation receipts, reports and stale flags; it cannot infer activity from registration. Recovery routes retain the affected tool/client identity and core capability checks.

- [ ] Write tests for independent consent, explicit transcript-root/history selection, no reads on ordinary refresh, reset consent preservation, unavailable vs zero reports, storage preview/cancel, unsupported rollback explanation, offline release retry and advanced full-removal review. Assert `checkEqual(transcriptRefreshCalls, 0)` after Home refresh and `checkEqual(configurationWrites, 0)` after changing appearance.
- [ ] Run native checks; observe old informational-only measurement rows fail the new actionable flow assertions.
- [ ] Implement task-oriented controls and report details, accessible Change CLI location even while disconnected, manual diagnostics beside problems, real operation history and advanced benchmark action with resource description/cancel. Confirm removal scope, data vs tool distinction and optional RTK reset before mutation. Keep no-collection state quiet; no empty large metrics on Home.
- [ ] Run native checks and installed synthetic preference/repair/cleanup/benchmark journeys. Review Light/Dark/System, reduced transparency/motion, long-path recovery and all control states; expected no clipped persistent actions or false enabled controls.
- [ ] Commit `feat(mac): make preferences reports and recovery actionable` with evidence and removal of confirmed dead presentation code.

## Task 10: Complete coverage, installed acceptance and final review

**Files:** Create `docs/evaluations/mac-companion/mac-app-coverage.md` and a dated final acceptance record; modify app README and relevant PLAN/ROADMAP references to actual status. Update existing `scripts/mac` acceptance harness where repeatable tests require it; no unrelated release workflow changes.

**Interfaces:** One coverage row per approved spec CLI capability, recording actual core contract, native route, tests and acceptance result. One final installed app/core artifact pair with exact path/version/hash/OS/client provenance and explicit limitations. Previously captured builds are historical evidence only.

- [ ] Audit every spec row against Tasks 1–9. Add a focused regression for any discovered failure before fixing it; do not replace missing behavior with an unsupported/completed claim. No unapproved deferral closes a row.
- [ ] Run `rtk cargo fmt --check`, `rtk cargo clippy --all-targets`, `rtk cargo test`, `rtk cargo doc --no-deps`, native installed-candidate checks, Swift format lint, Markdown formatting and `git diff --check`; expected zero errors/warnings/native failures, with existing intentional ignored tests recorded.
- [ ] Clean-install the final optimized app/core into a new prefix/profile. Test both installation orders, path/root changes, actual downloaded release when accessible, repeated launch/update identity and one menu icon. Compare relevant CLI behavior with checksum-verified stable. Preserve personal configs/conversations. Test every destination and task in both themes, grid/strip widths, long paths, keyboard-only setup/recovery, VoiceOver order and native accessibility settings. Record any unqualified gate as pending, not passed.
- [ ] Run the existing paired resource protocol: three baseline/candidate trials, 20-second settling, 60 one-second samples with panel closed/open, 15 manual refreshes; record interval CPU, RSS, app bytes, child cleanup and refresh latency. Investigate sustained regressions rather than declaring lightweight from binary size alone.
- [ ] Obtain one independent review of the final implementation diff per AGENTS.md. Challenge scope, claims, malformed inputs, privacy, races, preservation and recovery; fix important findings and rerun affected tests. Commit `test(mac): qualify task-oriented app journeys and coverage` and update the existing PR description with evidence. Stop at reviewable implementation and user acceptance; do not merge or release.

## Plan self-review and execution handoff

Spec mapping: installation orders/path/state preservation → Tasks 1–2, 7; composition/visual/interaction → Tasks 3, 7–9; catalog/lifecycle → Task 4; consent/storage → Task 5; complete context/advanced CLI tasks → Tasks 6, 8–9; resource/accessibility/release boundaries → Task 10. Each Review Focus input class has tests in its named task. No source or schema claims are based on a future implementation. Existing schema 1 inspection stays compatible through additive capability tags; new query envelopes are independently schema 1. Expand required fields only under a separately versioned contract if backwards compatibility demands it.

The approved specification authorizes this plan, not its unseen implementation. Preserve inline execution in the current branch after the user reviews this written plan. The writing-plans skill explicitly requires waiting for that review; no new product code is part of this checkpoint.
