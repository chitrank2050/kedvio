# Native Mac companion design

Status: revised written design approved by the user’s instruction to continue on 2026-11-02. The user approved the native dashboard/integration-manager direction and confirmed that the app is optional, both onboarding routes use the Rust core, and the CLI remains independently usable. This revision supersedes the earlier passive-companion scope; the reconciled implementation plan is approved for inline execution. Existing candidate code and [acceptance evidence](../../evaluations/mac-companion/native-acceptance.md) remain useful, but do not establish completion of this revision.

Visual review status (2026-11-04): after inspecting installed Headroom, the user approved a shared native translucent shell, narrow labeled navigation and a skippable first-run flow. The [visual specification](mac-companion-visual-spec.md) records the reconciled direction; [native acceptance](../../evaluations/mac-companion/native-acceptance.md#native-material-and-first-run-flow-2026-11-04) separates build-specific interactions from source renders. Final user satisfaction remains open; the old HTML and receipts are historical evidence.

Release scope: optional Kedvio Bar is part of v0.4.0. Interim GitHub releases remain 0.3.x; this design makes no version bump or release decision.

## Product goal

Give users one native place to answer: what has Kedvio configured, what evidence shows it working, and what should I do next? The first useful screen requires no workspace, measurement consent or provider account. Workspace tools are optional actions, not an onboarding prerequisite.

The app is a native interface over the Rust core. Every essential operation exposed in the app is also available through the CLI using the same core implementation and selected state root. CLI installation does not install or launch the app. Closing or removing the app leaves the durable CLI and its configured integrations usable. Explicit core uninstall is a separate operation.

The [competitive review](../../evaluations/mac-companion/competitive-review.md) informs setup transparency, actionable integration health, freshness and reviewable changes. Kedvio retains its non-proxy architecture; this revision does not add provider accounts, routing, quota scraping, broad IDE expansion or an optimization daemon. Broader integrations remain parked.

## Alternatives and trade-offs

A passive report viewer is smaller but leaves setup and integration health unexplained. A proxy-driven desktop app could observe an in-path pipeline, but adds a resident service and changes Kedvio's trust boundary. Choose the native control center over the existing core: it solves onboarding and status without a proxy, at the cost of explicit management contracts, durable-engine installation and broader mutation tests.

```mermaid
flowchart TD
    App[Optional native app] --> Gateway[Typed CLI command gateway]
    Terminal[Terminal CLI] --> Core[Durable Rust core outside app bundle]
    Gateway --> Core
    Core --> Adapters[Client adapters and managed receipts]
    Core --> Reports[Aggregate reports and qualified status]
    Core --> Context[Pack, outline and map]
```

## First complete workflow

1. Open Kedvio to a native Dashboard, showing connection/setup state and useful next actions without selecting a workspace.
2. Connect to an existing compatible durable CLI, or explicitly install the matching bundled engine into independent core storage.
3. Inspect supported client integrations, their mechanisms and verified configuration state. Choose a supported action and review its concrete effects.
4. Apply through the core, verify the result and show remaining work. Consent for ordinary metrics and cache-history ingestion remains separate from integration configuration.
5. Return to the Dashboard. Packing is an optional Workspace tools action. Terminal users can perform the same supported management operations without the app.

Missing reports never prevent integration inspection. Missing engine compatibility prevents execution with a clear connection action, not an unexplained disabled interface. A newly installed client, empty history and consent-off are useful states, not application failure.

## Native surfaces

| Surface         | Responsibility                                                                     | Workspace required?                          |
| --------------- | ---------------------------------------------------------------------------------- | -------------------------------------------- |
| Dashboard       | Engine identity, integration summary, qualified results, freshness and next action | No                                           |
| Integrations    | Supported client mechanisms, configuration/drift, review/apply/disable             | Only for an explicitly project-scoped action |
| Workspace tools | Existing pack, bounded preview, full copy and atomic export                        | Yes                                          |
| Diagnostics     | Explicit compatibility and health investigation                                    | No                                           |
| Settings        | Engine connection, root, refresh and independent privacy choices                   | No                                           |

A normal native window owns detailed navigation; the menu-bar popover directly exposes output estimates, prompt-cache coverage, freshness and grouped integration status. Client rows target their expanded setup section; Pack workspace opens the workspace flow. Refresh, Settings and Quit remain available, while Show dashboard is a secondary action. Repeated selection must reveal the target again. The current terminal-launch action is labeled Open terminal dashboard. Native and terminal dashboards use the same core/state contracts but retain layouts appropriate to each interface.

Use SwiftUI/AppKit/Foundation, no Node project or third-party UI runtime. Retain the Apple Silicon/macOS 14 deployment target, with minimum-OS runtime qualification still required. Use restrained materials on navigation, system typography and no continuous decorative animations. Manual refresh owns no periodic refresh timer; optional automatic refresh uses one tolerant timer only while awake. The app itself consumes resources while open; measure that footprint rather than advertise zero resident overhead for the UI.

## Four independent state dimensions

- Engine connection: absent, incompatible, available or failed. Display selected executable, root and core/app compatibility. A matching version string alone is insufficient.
- Integration configuration: not detected, not configured, configured and verified, drifted, unsupported or unavailable. Verification describes inspected configuration, not authentication or proof of an active session.
- Recorded activity: only events or observations actually exported by the core, with source, time and coverage. Unavailable attribution stays unavailable; do not infer per-client execution from a global marker or receipt.
- Measurement consent: separate ordinary-output recording and per-source cache-ingestion choices, including retained historical data after collection is disabled.

Explain mechanisms separately: Claude Code output hook, OpenCode output plugin, Codex managed guidance and configured MCP tools are different capabilities. Do not collapse them into an always-saving green indicator. Configured guidance does not prove the agent followed it; a registered MCP entry does not prove a tool was invoked. Unsupported actions remain unavailable with a reason.

Dashboard result cards retain estimated command-output reduction separately from observed covered cache-read input share. Unknown, known zero, partial, unavailable and stale remain distinct. No live KV-memory, remaining quota, causal invoice savings, session timeline or daily breakdown without the required evidence contract. Show reporting periods only when supplied by the source.

## Rust core and machine contracts

Rust owns detection, capability checks, planning, configuration, downloads, backups, receipts, validation, consent and aggregate reporting. Swift owns presentation, navigation, explicit user intent, preferences and job lifetime. Views consume typed snapshots and submit typed requests; they never parse raw transcripts or edit client configuration.

Add versioned JSON boundaries for core capabilities/paths, integration inspection, management plans and operation outcomes. Exact CLI syntax and Rust/Swift types belong in the reconciled implementation plan. Existing human CLI routes remain supported and must call the same operation implementations. Do not scrape human status output or treat existing unversioned setup JSON as the final management API.

Passive inspection is bounded and content-free: no configuration mutation, provider calls, tool launches or implicit ingestion. Expensive diagnostics remain explicit. Preserve independent report failures and last-good snapshots with stale/error labels. Probe capabilities again after an engine change; unknown required schemas or incompatible actions fail visibly.

Inspection checks actual configuration against managed receipts and expected mechanism content, with source and reason for each status. A marker/file existing is insufficient to label an integration verified. Partial inspection errors must not erase unrelated healthy results.

## Durable engine and installation ownership

The proposed app bundle carries the matching Rust executable as a bootstrap source, not as the permanent target of client hooks or MCP entries. App-first onboarding previews and explicitly installs a durable executable at the selected core root's bin/kedvio, outside the app bundle, through Rust-owned installation logic. Reject a managed install/root inside the app bundle or temporary build staging; qualify ownership and symlink boundaries before replacement. Default macOS state continues to come from KedvioPaths, not a separate Swift path convention. Custom roots remain explicit.

Reuse a compatible existing durable installation when selected. Discover bounded known candidate locations without executing every PATH entry. Show conflicting copies, exact paths and compatibility; never silently choose or overwrite a cargo/Homebrew/user-managed installation. Advanced external-core selection remains available. The app uses one selected durable engine/root for reports, management, packing and terminal handoff.

Bootstrap validates the copied artifact and capabilities before atomic activation; failures preserve the previous executable. Replacing a managed core requires a concrete reviewed update and rollback policy, never an automatic startup update. Configuration references must target the durable executable, not a temporary build or app-bundle path. Removing the app therefore cannot remove the engine used by those references.

Offering a terminal command is a separate explicit install/link action, with conflict checks and owned receipts. It does not silently edit shell profiles or replace ~/.cargo/bin/kedvio. A shell resolving another installation is reported as a conflict with a resolution action. CLI-first installs continue to work without the app or any app preferences.

Public signing/notarization, release-artifact verification, updater policy and distribution remain separate gates. Pipeline owns versions and CHANGELOG. No release or public-package publication is authorized by this design.

## Integration actions and shared onboarding

The initial native controls cover supported existing core client mechanisms, with capabilities deciding which actions are available. Optimize enable/disable for Claude Code, Codex and OpenCode must describe their different effects. Existing VS Code/Antigravity MCP scope remains qualified separately; do not imply their acceptance proves every integration works. Additional clients and provider management stay parked.

Use inspect, plan, review, apply and verify for each supported change. A core-generated plan identifies action/client/root/engine, paths, managed effects, prerequisites, network/download effects and ownership/precondition fingerprints. Its UI preview is sanitized; plans and backups must not leak existing credential values through stdout, logs or metrics. Sensitive plan state, if needed, stays in core-owned private files.

Apply only the reviewed plan. Revalidate engine/root and configuration fingerprints under the core mutation lock; intervening edits require a new plan. Untrusted client-supplied plan fields cannot authorize arbitrary writes or select arbitrary executables. Replayed or concurrent application must not repeat committed effects: resolve an already-completed operation from its receipt, or return an explicit conflict/partial-recovery result. Preserve format through ClientAdapter and configuration utilities. Create backups before changes, verify after writes and respect receipt ownership.

Whole-operation completion must be truthful: each committed step is recorded; a multi-file failure reports partial completion and safe recovery rather than claiming global atomicity. Cancel before an uncommitted step prevents that step; a committed change is not undone implicitly by UI cancellation. Undo/removal restores only managed changes when safe, preserves later user edits and reports conflicts. Rust owns these semantics for both interfaces.

Setup and optimization never implicitly enable metrics or transcript ingestion. Source collection, history choice and reset remain separately reviewed core operations. Downloading runtimes/tools requires visible effects and a bounded cancellable installation job; no hidden install on app startup. Actions without a qualified core plan/apply contract remain visibly unsupported until that contract exists.

## Workspace and process boundaries

Retain the existing pack service, private staging, plain-text preview, full copy/export, redaction-on policy and original-format data. The initial budget is 32,000 estimated tokens; app maximum is 524,288 and serialized artifact maximum is 2 MiB. Preview is capped at 64 KiB and clearly marked when partial. No automatic AST/TOON conversion or app switch is introduced.

Reject workspaces containing application/core state or staging. Generate outside the accepted workspace. Only completed validated output becomes exportable. Export uses a destination-side private temporary and atomic replacement after an explicit overwrite decision. Cancellation before commit preserves an existing destination; after commit, report completion. Never export into owned staging or its aliases.

Retain literal argument arrays, credential-free environment for passive work, concurrent bounded stdout/stderr and owned process groups. Refresh queries have a 10-second deadline and 2 MiB stdout cap; pack has 60 seconds/2 MiB; explicit diagnostics and pending terminal handoff have 30 seconds. Stderr is bounded to 32 KiB. Management/install jobs require their own qualified bounds and structured progress; do not reuse the short report timeout or force-kill a transaction at its commit boundary.

Maintain one refresh generation and one mutating management job at a time. Core locks arbitrate app/CLI races. Discard stale results on engine/root changes. Optional 60-second automatic report refresh pauses for sleep; manual-only remains the initial setting and refresh never implies ingestion. On cancellation/quit, cancel and await app-owned jobs; terminate only proven owned processes. After a two-second termination grace, escalation is limited to jobs whose core cancellation/commit contract permits it. Interactive terminal dashboards remain independently owned.

## Single-instance lifecycle and local testing

A stable app identity must reuse the existing UI instance on ordinary launch. App replacement must not leave an old instance plus a new menu-bar item. Qualify direct/concurrent launch and managed-update behavior separately from ordinary LaunchServices reuse; do not claim that the existing staging lock already enforces UI exclusivity.

Development identities stay separate from distribution. Fresh test identities intentionally permit isolation, so the harness owns their lifecycle and verifies they exit. Cleanup compares canonical expected and observed paths, not resolved /tmp against unresolved /private/tmp. Stop only the verified owned test applications; do not kill by executable name or close the user's terminal. After testing, verify either zero test instances or one explicitly retained instance.

## Acceptance and delivery

Keep one delivery PR with coherent core, native, installation and acceptance commits. Existing process/decoder/export implementations and comparison/research evidence are retained. Reconcile the implementation plan against this design; its older passive scope is not sufficient approval to implement these new management/installation boundaries.

Test fresh CLI-only onboarding, app-first onboarding, existing compatible/incompatible installations, conflicting PATH copies, custom roots and app removal while core integrations remain usable. Native Dashboard must work without a workspace; consent-off and absent history must retain integration controls. Prove shared state by applying in CLI and observing in app, then reversing an app operation through CLI.

Test each mechanism's truthful status, drift, missing/partial inspection, schema compatibility, reviewed-plan rejection after edits, app/CLI lock contention, replay/concurrent apply, cancellation and partial recovery, ownership-preserving disable/undo and secret-free previews. Missing or inaccessible source data must not appear as healthy zero.

Run the repository Rust gates, native checks, content checks and independent final review. Clean-install into isolated state on this Mac and qualify native onboarding, Dashboard, integration review/apply/disable, packing, keyboard/VoiceOver, appearance/reduced motion, actual sleep/wake, terminal handoff and quit/update cleanup. Record exact artifacts and unperformed tests. Native inspection restrictions must not be bypassed. Minimum-OS, idle/refresh/energy and public distribution claims require their own evidence.
