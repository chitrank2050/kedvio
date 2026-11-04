# Optional Mac control center implementation plan

> **For agentic workers:** Use executing-plans to implement this plan inline, task by task, with one independent final review. Keep all commits in PR #31; do not merge or publish automatically.

**Status:** Revised design approved by the user's instruction to continue on 2026-11-02. The user approved inline implementation with “do it”; core/native runtime implementation and the independent review fix pass are implemented; final evidence and unqualified native gates are recorded below. Earlier reporting/packing code and evaluation evidence are retained; this is the next working increment of the same delivery, not another planning-only PR.

**Release scope:** v0.4.0, including optional Kedvio Bar. Interim releases remain 0.3.x; no version bump or release is authorized here.

**Goal:** Make the optional native app a workspace-independent Dashboard and integration manager over the same independently usable Rust core as the CLI.

**Architecture:** Rust exposes versioned, content-free inspection plus reviewed management operations. Swift presents those contracts and owns UI/job lifetime. A durable executable outside the app bundle serves both routes; the bundle is only a bootstrap source. Keep the existing tested report, process and workspace/export services.

**Tech stack:** Existing Rust dependencies, SwiftUI/AppKit/Foundation and existing standalone native checks. No Node app dependencies, service/proxy, new production parser/codec or version changes.

**Spec:** [Revised app design](mac-companion-design.md). Earlier evidence: [native acceptance](../../evaluations/mac-companion/native-acceptance.md), [comparison](../../evaluations/context-comparison/verdict.md), [research decisions](../../evaluations/pack-compaction/followup/decisions.md).

## Global constraints

- CLI installation/onboarding remains independently complete; app installation is opt-in. App removal preserves the durable CLI and its integrations.
- No workspace is required for Dashboard, global integrations or diagnostics. Opening the app enables no collection, configuration change, download or provider request.
- Versioned JSON stdout; controlled typed failures on stderr/nonzero exit. Unknown required schemas fail visibly. No raw transcripts, prompts, configuration secrets or command arguments in metrics/logs.
- Mutations use ClientAdapter, format-preserving utilities, backups, receipts, lock/revalidation and verify-after-write. Preserve intervening user edits.
- Apple Silicon/macOS 14 deployment target; actual minimum-OS behavior remains unqualified until tested there. Pipeline owns versions/CHANGELOG. Public distribution stays held.
- Manual refresh default; optional 60 seconds paused during sleep. Report 10 seconds/2 MiB, diagnostics and terminal launch 30 seconds, pack 60 seconds/2 MiB, stderr 32 KiB, preview 64 KiB. Management uses its own contract below.
- Keep original-format production data and lexical outlines; AST/TOON research does not authorize adoption. Broader clients/accounts/routing remain parked.

## Review focus

1. An old cargo/Homebrew CLI and bundled seed coexist: no silent overwrite or execution of an untrusted PATH candidate; both interfaces identify their exact selected core/root.
2. User edits config after preview, or CLI and app apply together: reject stale plans under the lock and never overwrite the new edits.
3. Disable one client while another is configured: remove only the selected owned mechanism; preserve unrelated integrations and shared dependencies.
4. App disappears or cancellation arrives during a commit: report committed/partial/unknown state truthfully and recover from receipts without repeating effects.
5. A fresh identity or app replacement leaves extra icons: enforce same-identity UI exclusivity and verify test-process cleanup using canonical paths.

## Task 1: Stable core inspection and truthful integration state

**Files:** Create `src/management/{mod.rs,models.rs,inspect.rs}`, `src/commands/inspect.rs`, `tests/management_inspect_test.rs`. Modify `src/lib.rs`, `src/commands/mod.rs`, `src/cli.rs`; reuse client adapters, `KedvioPaths` and receipt readers. Extend `src/clients/mod.rs` only where a mechanism cannot be inspected safely through an existing read interface.

**Interfaces:** `management::inspect::inspect(paths: &KedvioPaths, home: &Path) -> Result<Inspection, KedvioError>`; `kedvio inspect --json` emits schema 1. `Inspection` contains core version/executable/root, advertised management/report schemas, supported actions, independent integration items and consent availability. Each integration has client, mechanism, configuration status, reason and supported actions; activity remains nullable unless a qualified core source exists. No client-version subprocess or doctor/tool probe during passive inspection.

- [x] Write `inspection_is_read_only`, `receipt_without_registration_is_drifted`, `changed_registration_is_not_verified`, `missing_consent_is_not_disabled_optimization`, `independent_inspection_failure_is_preserved`, and `global_counts_are_not_client_activity`. Assert no filesystem changes, process/provider invocation or secret values in JSON; known absence and inspection errors differ.
- [x] Run `cargo test --test management_inspect_test`; observe missing-command/contract failures before implementing.
- [x] Implement the typed schema and bounded actual-configuration comparisons. Reuse supported mechanism identifiers: Claude hook, OpenCode plugin and Codex managed guidance. Scoped MCP inspection joins management in Task 2 because its workspace/artifact grants must remain explicit. Do not infer authentication or invocation from configuration. Retain existing human status commands; replace misleading active labels with verified/unknown configuration language using this core inspection.
- [x] Run the new tests, affected optimizer/MCP tests and Rust formatting/Clippy. Commit the independently usable CLI inspection feature.

## Task 2: Reviewed shared management and scoped integration changes

**Files:** Create `src/management/{plan.rs,apply.rs,operation.rs}`, `src/commands/manage.rs`, `tests/management_plan_test.rs`, `tests/management_apply_test.rs`. Modify `src/commands/{setup.rs,optimize.rs}`, existing scoped MCP dispatch, `src/cli.rs` and adapter ownership helpers as required; keep their existing human routes.

**Interfaces:** `ManagementRequest` is a serde tagged enum, never arbitrary file operations: `SetupClient { client, client_executable: Option<PathBuf> }`, `EnableOptimizer { client }`, `DisableOptimizer { client }`, `ConnectMcp { client, workspace_roots: Vec<PathBuf>, artifact_ids: Vec<String> }`, `DisconnectMcp { client }`, `InstallCore { seed: PathBuf, expected_sha256: String }`, `LinkTerminal { destination: PathBuf }`. Client is a validated supported enum. This delivery preserves global client entries with explicit existing workspace/artifact-ID grants; project-local configuration and arbitrary artifact-root grants are deferred. MCP actions in this enum target Kedvio’s existing stdio server and grants, not arbitrary server JSON. `plan(paths: &KedvioPaths, home: &Path, request: ManagementRequest) -> Result<PlanPreview, KedvioError>` returns schema 1 with a random opaque plan ID, sanitized effects, prerequisites, engine/root fingerprints and expiry (15 minutes). Private plans live under `root/management/plans` with owner-only permissions. `apply(paths: &KedvioPaths, home: &Path, id: &str) -> Result<OperationResult, KedvioError>` regenerates the exact reviewed action and validates preconditions under `StateLock`. CLI: `kedvio manage plan --action ACTION [--client CLIENT] --json`, `apply --id ID --json`, `operation --id ID --json`, `cancel --id ID --json`.

Supported action tags for this delivery: `setup-client`, `enable-optimizer`, `disable-optimizer`, `connect-mcp`, `disconnect-mcp`, `install-core`, `link-terminal`. Setup uses existing catalog/SetupPlan but adds exact config/ownership/network effects; its old dry-run is not approval of an unconstrained later setup. MCP uses existing scoped root/grant contracts, with no new client qualification claims. Consent remains through existing explicit core routes; no setup action enables it.

- [ ] Write tests for plan tampering/unknown actions, wrong home/root/engine, expired plans, symlinked plan paths, config/receipt/catalog drift after preview, lock contention, replay, partial completion, cancellation, sanitized diffs and ownership-preserving recovery. Assert a completed replay returns its recorded result and applies no second mutation.
- [x] Add `disable_selected_client_preserves_other_mechanisms` and `global_disable_remains_explicit`; extend `optimize disable --client CLIENT` while preserving the existing explicit global-disable route. Removing one client must not disable the marker/dependencies still needed by others. Verify actual managed content before removal.
- [x] Observe failures with the new test targets and affected optimizer tests, then implement shared operations. Both old CLI wrappers and management apply delegate to the same mutation functions; no Swift-only behavior. Refactor existing setup confirmation from execution so the reviewed plan can pin execution effects.
- [x] Persist private operation state: pending/running/completed/cancelled/partial; report committed step IDs, safe recovery and verification separately. Cancel requests create a validated core-owned cancellation marker without blocking behind the mutation lock. Check it before each uncommitted step; do not implicitly undo committed work. Interrupted running operations require reconciliation before replay, not blind reexecution.
- [x] Set a 600-second management operation deadline; request cancellation at expiry and expose finishing/recovery state rather than applying the generic report runner's two-second force-kill to a commit. Structured progress comes from bounded operation snapshots, not config-bearing subprocess output. Test cancellation acknowledgement around the commit boundary and all install child ownership.
- [ ] Run both management test targets, optimizer/MCP/setup/transaction regressions and Rust gates. Commit core planning/execution and scoped-disable changes as coherent commits.

## Task 3: Durable engine bootstrap and terminal installation consistency

**Files:** Create `src/management/bootstrap.rs`, `tests/core_bootstrap_test.rs`; modify core path/install helpers, `src/management/{plan.rs,apply.rs}`, `scripts/mac/build-app.sh` and `apps/kedvio-bar/README.md`.

**Interfaces:** `bootstrap::{preflight,install}` implement Task 2 install-core through the authenticated locked plan record; advertise it only after this task passes. Managed destination is the real executable `root/bin/kedvio`; seed is bundled under `Contents/Helpers/kedvio`. Terminal link uses explicit `link-terminal` with a reviewed absolute destination; it never silently changes PATH or overwrites an unmanaged file. The authenticated private record is validated under the core lock; user-supplied edited preview JSON is never executable.

- [ ] Write tests for fresh app-first install, reused compatible CLI, incompatible cargo copy, seed changed after preview, failed copy/validation preserving old binary, symlinked/root-inside-app/temp-staging destinations, explicit terminal-link conflict and removal of the app bundle while the installed core still works.
- [x] Observe failures, then implement private destination staging, artifact/capability validation and atomic activation with retained rollback evidence. No network is needed for copying a packaged seed. Replacing a managed executable is an explicit reviewed action; unmanaged installations are never overwritten. Preserve an existing usable destination on failure.
- [x] Accept an explicit trusted engine artifact when building the development bundle; verify and record its identity/capabilities, copy it as seed and sign only after staging is complete. Do not silently bundle the shell's old PATH binary. All newly configured executable references target the durable core, not seed/app/temporary paths; test hook/MCP behavior after app removal.
- [ ] Run bootstrap/management tests, build a fresh isolated bundle and verify signature, seed and executable hashes. Commit bootstrap, packaging and its evidence together.

## Task 4: Native connection, Dashboard and typed management gateway

**Files:** Add `Models/Management.swift`, `Services/{CoreConnection.swift,ManagementService.swift}`, `Views/{DashboardView.swift,MainView.swift}` under `apps/kedvio-bar/Sources/KedvioBar`; modify App.swift, AppModel.swift, Preferences.swift and OverviewView.swift. Add `ManagementTests.swift` and connection/state checks to CheckMain.swift.

**Interfaces:** `CoreConnection.inspect() async -> ConnectionSnapshot` uses Task 1 schema; `ManagementService.plan(_ request: ManagementRequest) async throws -> PlanPreview`, `apply(_ id: String) async throws -> OperationResult`, `operation(_ id: String) async throws -> OperationResult`, `cancel(_ id: String) async throws`. Swift DTO names/required fields match Task 1/2 JSON fixtures exactly. MainView owns Dashboard/Integrations/Workspace tools/Diagnostics/Settings navigation; the popover is only summary plus Open Kedvio/refresh/quit.

- [ ] Write native checks for missing/unknown schemas, wide/null counters, incompatible engine, conflicting installation candidates, stale root/engine generations, unavailable versus configured versus observed activity, and a Dashboard with `workspace == nil` and consent off. Assert no management/download action on launch/refresh.
- [x] Run `KEDVIO_TEST_CLI=<fresh-cli> sh scripts/mac/test.sh` and observe the new checks fail, then implement typed inspection and connection states. Known executable locations are inspected/displayed without executing every PATH candidate. User selects a trusted compatible durable engine; offer explicit bootstrap when needed.
- [x] Implement native Dashboard and separate compact popover. Show the four state dimensions and one relevant next action. Rename terminal handoff Open terminal dashboard, using the same selected durable executable/root. Settings retain advanced external-core/root selection; app changes invalidate all stale operations/previews.
- [ ] Preserve existing report/stale/cancellation behavior and pack services. Run native checks, Swift formatting and a fresh direct build. Commit the useful workspace-independent reporting/navigation slice.

## Task 5: Native reviewed onboarding and integration controls

**Files:** Add `Views/{IntegrationsView.swift,PlanReviewView.swift,OnboardingView.swift}`, extend AppModel.swift and ManagementService.swift; add `ManagementLifecycleTests.swift` and CheckMain entries.

**Interfaces:** AppModel exposes independent inspection, selected plan, active operation and recovery state. Only the currently displayed plan ID can be applied; client/root/engine changes discard it. No UI toggle writes a config directly. Task 2 operation states drive progress/cancel/recovery; generic CLIProcessRunner must not force-kill a mutating operation at a commit boundary.

- [ ] Write checks for connect-existing and explicit-bootstrap onboarding without workspace/consent, preview cancellation/no writes, plan invalidation after edits, unsupported actions, per-client disable preserving others, external CLI changes appearing on refresh, and app/CLI lock contention.
- [x] Write cancel/quit checks with an operation paused before commit and after commit: pending effects are prevented, committed effects reported, existing exports preserved, and UI cannot claim rollback from merely cancelling a task. Recovery of an interrupted operation requires core reconciliation; no opaque success spinner or unverified success label.
- [x] Observe failures, then implement explicit review/apply/verify flows for advertised supported actions. Show exact files/effects/downloads without secret values. Native controls retain CLI-equivalent operations and independent consent choices; no provider sign-in or extra IDE expansion.
- [ ] Run all native checks plus real fresh-CLI management integration in invented HOME/root fixtures. Apply via CLI and observe native state, then apply through the native service and inspect/disable via CLI. Commit onboarding/controls and fixtures.

## Task 6: Single-instance lifecycle and clean local acceptance

**Files:** Add `Services/AppInstance.swift` and `Tests/KedvioBarTests/InstanceTests.swift`; modify App.swift, `tools/mac-companion-acceptance/run.py`, scripts/mac as needed and native acceptance docs/receipts. Keep generated bundles/caches/archive/user settings ignored by `.gitignore`; source fixtures and evidence stay trackable.

**Interfaces:** `AppInstance.acquire(identity: String, directory: URL) throws -> AppInstance?` holds a per-identity lifetime lock before initializing AppModel or exposing the menu bar; duplicate launch activates the existing app and exits without initializing a second model. Use lock ownership rather than racing process enumeration. Development identities remain isolated; the harness owns and reaps only the processes it launches and checks canonical expected/observed paths for explicit stale-test cleanup.

- [ ] Reproduce direct/concurrent same-identity launch before the guard; add lock contention/release/crash recovery tests and a native receipt proving one menu item/instance after repeated ordinary launches and bundle replacement. Do not infer UI exclusivity from the staging lock.
- [x] Implement the guard without terminating another identity or a process selected by name. App quit awaits owned management jobs according to their commit contract; Terminal remains independent. Cleanup verification requires real user-session visibility, not a sandboxed empty application list.
- [ ] Clean-install both artifacts into new isolated state on this Mac. Exercise CLI-first/app-first onboarding, incompatible/conflicting installs, workspace-free Dashboard, native plan review/apply/disable and shared-state changes, pack/export/cancel, app removal/core survival and relaunch. Do not import real transcripts or mutate normal client profiles.
- [ ] Exercise native keyboard/VoiceOver, light/dark/reduced motion, sleep/wake, diagnostics, allowed terminal handoff and quit. Record exact hashes, user-observed versus tool-observed evidence and every unperformed gate; never bypass native inspection restrictions. Measure idle/refresh resources before performance claims; newer host is not minimum-OS proof.
- [ ] Update acceptance, app README and scope completion from evidence only; commit the lifecycle fixes and clean-install results. Keep PR draft while material acceptance or implementation remains incomplete.

## Task 7: Whole-delivery verification and review

- [ ] Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo doc --no-deps`, native checks/Swift formatting and repository content checks. Run research/comparison regressions only if touched; preserve their historical no-adoption decisions.
- [x] Request one fresh whole-branch review of contracts, bootstrap ownership, config races, partial recovery, duplicate instances, consent and workspace independence. Resolve material findings with failing-before/fixed-after tests; record remaining limitations.
- [ ] Push coherent commits to PR #31, update its description around the actual implemented result, and report readiness to the user. Do not merge, change versions/CHANGELOG or release. User decides when Kedvio Bar is satisfactory.

## Existing evidence and execution choices

Earlier commits implement comparison controls, report/pack services, atomic export and isolated AST/TOON probes; do not redo them. Native checks use the same service/model sources through standalone CheckMain because this CLT SDK lacks XCTest/Swift Testing. Direct swiftc avoids SDK search-path/deprecated-backend warnings. The earlier test run passed 21 native groups and the Rust gates; these results do not prove the new management/bootstrap paths. Continue in the existing feature checkout as requested, with an ignored local ledger and coherent commits in PR #31.

## Execution result and explicit limits

The runtime implementation covers all seven reviewed actions, durable app-first installation, explicit client-executable setup prerequisites, native onboarding/integration controls and authenticated operation history. The one whole-branch review found two Important issues: a hanging native plugin child and an external connection to an app-bundle seed. Both entered the regression fix pass. Native plugin commands now have bounded output, a per-command timeout and cooperative cancellation checks; ordinary management/Advanced connections reject bundled/staging engines and aliases. Bootstrap remains the explicit exception.

Unchecked compound acceptance items above are not silently waived. Automated suites and a real clean OpenCode setup exercise the shared contracts. The user observed a workspace-free Dashboard and one icon. Native automation is unavailable, so revised review-sheet interaction, accessibility, appearance, actual sleep/wake and minimum-OS qualification remain open. The inherited-TMPDIR instance-lock finding is fixed by the OS per-user cache namespace, descriptor-relative lock opening and cross-process environment-isolation regression. See [native acceptance](../../evaluations/mac-companion/native-acceptance.md) for historical versus final observations. PR #31 remains draft until the user is satisfied; no release is authorized.

## Approved material and first-run increment

The user’s November 4 “continue” approved inline implementation after live Headroom review. Implemented the shared behind-window material, narrow labeled rail, translucent reading groups, action feedback, skippable local first-run progress/replay, and a useful Home setup action with quiet client rows. Existing reviewed Rust operations, explicit trusted-core selection and independent consent are unchanged. Native first-run lifecycle checks pass; real isolated bundled-core installation, review cancellation, completion restart and synthetic packing/export are recorded in [the material receipt](../../evaluations/mac-companion/material-validation.json). The final native Home/menu pass completed after the user manually unlocked the Mac: layout, menu additional-client routing and the Home setup action were verified. User satisfaction and broader qualification remain open; no merge/release.
