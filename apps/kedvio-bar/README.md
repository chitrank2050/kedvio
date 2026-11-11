# Optional Kedvio Mac companion

An optional native interface for installing, configuring and using Kedvio, with a menu-bar panel and focused context tools. The CLI works independently; ordinary Kedvio installation does not install or launch this app.

## Build and open

On Apple Silicon with the Swift toolchain and macOS 14 SDK or newer:

```sh
sh scripts/mac/build-app.sh /private/tmp/Kedvio-Dev.app com.kedvio.companion.dev /absolute/trusted/kedvio
open /private/tmp/Kedvio-Dev.app
```

Choose a fresh output path; the script refuses to replace an existing bundle. This is an ad-hoc development build, not a signed/notarized distribution. SwiftPM's `Package.swift` is also available for development; the scripts use `swiftc` directly so the installed Command Line Tools do not require XCTest or full Xcode. No package dependencies are fetched.

First launch offers skippable, resumable setup inside the menu panel, without requiring a workspace or measurement. Choose a trusted existing CLI, explicitly check an official release, or review installation of the bundled, hash-verified CLI into durable local storage. No release lookup happens on launch. Detected executables are candidates, not automatically trusted or executed. Client setup and workspace grants use reviewed core operations; measurement consent stays separate. Replay setup through Settings → Getting started.

Home, Tools, Context and Settings stay in the panel. Measurements and Diagnostics are nested tasks with a contextual Back action. Pack, Outline, Map, artifact retrieval and guideline suggestions open focused, retained task windows. Pack is also available with `--workspace`. Ordinary launch and reopen create no browsing window. An optional reviewed terminal link leaves other installations and PATH unchanged. Advanced connections reject app-bundle/staging executables and aliases to them; bundled seeds are reserved for reviewed bootstrap.

Repeated launches with the same bundle identity use one OS per-user lock namespace before model/refresh startup, independently of `TMPDIR`, `HOME` and the selected core root. The lock is opened relative to a verified directory descriptor, with owner/permission/link checks. An unavailable or unsafe OS namespace fails closed rather than falling back to launch-specific storage.

## Native interface

Home prioritizes recovery, connection and useful next actions. Configured clients appear independently of optional measurement; recorded results link to details without empty metric cards. Tools groups mechanisms by client and exposes the shared catalog with eligible install/update/repair/rollback/remove reviews. Connection grants belong to the individual client editor. Installation paths and connection selection live in Settings, and diagnostics remain manual. Workspace packing is optional.

The panel uses system typography, semantic colors, a four-destination labeled strip with a subdued native backdrop. Its maximum size is 620 × 640 points, clamped to the host display with 16-point clearance; widths below 520 points use a two-by-two navigation grid. The content canvas, reading groups and operation banner stay opaque. Shared spacing, typography, symbol alignment slots and button feedback apply across setup, reviews and the pack editor without stacking blur views. Reduced transparency uses opaque surfaces, reduced motion disables navigation/intro transitions and the connection-editor animation, and increased contrast strengthens panel boundaries. Exact reviewed effects and network access remain visible before Apply; retained operation details remain available even when the follow-up refresh fails.

## Integration controls

Dashboard distinguishes the connected engine, verified integration configuration, recorded results and measurement consent. Configuration alone does not prove execution. Integrations can review supported optimizer enable/disable actions for Claude Code, Codex and OpenCode through the shared Rust management interface. The review names the action, client, executable, state root and affected paths; no configuration changes occur before Apply.

The core revalidates reviews, preserves backups and user edits, verifies results and records partial/cancelled outcomes. Disabling one client preserves other mechanisms. Cancellation requests cooperative core cancellation; a configuration commit already in progress is allowed to finish. Settings and workspace jobs are disabled while management is active. Quitting the app does not remove configured integrations. Catalog setup, durable bootstrap, terminal linking and scoped MCP connect/disconnect use the same reviewed core operations. Claude/Codex catalog setup explicitly asks for the native client executable before downloads. Native marketplace installation delegates to that client and is not version-pinned; committed steps and partial failures remain visible in operation history. MCP reviews require explicit workspace grants and optionally exact artifact IDs. Backend configuration support does not qualify every IDE as natively tested.

## Workspace packing

Select a directory, XML/Markdown/JSON format and a positive estimated token budget. The initial budget is 32,000; the app supports at most 524,288 estimated tokens and a 2 MiB serialized artifact. Larger jobs can use the CLI directly. Credential screening remains enabled, but is bounded pattern detection, so inspect output before sharing.

Packing uses existing CLI traversal, lexical compaction and fail-closed budgeting. JSON and other data retain their original format. The app does not enable experimental AST/TOON modes. Workspaces containing app/Kedvio state or staging are rejected.

Results stay in private staging. The plain-text preview is capped at 64 KiB; Copy and Export use the full artifact. Export asks for a destination and overwrite choice, then atomically replaces it. Cancellation before the commit preserves an existing destination; a completed commit remains completed. Panel navigation preserves the current job and preview. Discard bundle, changing the selected core/workspace or pack settings, and quitting remove owned staging; startup cleans only recognized abandoned staging entries. Clipboard contents and explicitly exported files remain under your control.

## Context tasks and preferences

Outline is a screened lexical declaration view, not AST parsing. Map ranks conservative workspace file dependencies; ambiguous references stay unlinked. Its native input bound is 8 MiB / 4,096 entries. Retrieve an artifact by an explicit hexadecimal ID. Guideline suggestions read bounded recent commit subjects and local learning artifacts only after an explicit request; selected generated rules require a separate review and Apply. Results remain privately staged until Copy or Export.

Settings controls output recording and Claude/Codex cache observations independently. Count resets preserve consent and source checkpoints. Artifact cleanup previews exact candidates and moves them into recovery backups; it does not claim to reclaim backup disk space. External RTK history reset is unavailable with an explicit reason. Advanced Settings provides selected managed removal, durable operation history and a cancellable synthetic local benchmark without provider requests.

## Reports and diagnostics

Refresh reads aggregate CLI exports only. Manual-only refresh is the initial setting and schedules no periodic report timer; automatic 60-second refresh is optional and pauses during sleep. Opening the app enables neither ordinary metrics nor transcript ingestion. Passive refresh never opens raw transcripts or acquires provider credentials. Settings offers separately reviewed consent, explicit source/history selection and an explicit Read observations action; that action reads only the selected consented source.

Estimated command-output reduction and observed covered cache-read input share are separate. Unknown, known zero, consent-off, partial and stale results remain distinct. Neither metric is a live quota/context-window gauge or verified invoice saving. Displayed costs retain the CLI's stated assumptions.

Diagnostics is manual and inspects the selected installation through `doctor --json`. Detection is not authentication or native-client qualification. **Open terminal dashboard** explicitly opens a terminal and may trigger macOS Automation permission; the interactive terminal survives companion quit. Dashboard handoff changes no shell profile; separately reviewed catalog setup can update profiles and lists those effects first.

## Visual comparison

The window-style menu uses an explicit preferred height with a scrolling middle and fixed header/footer; a maximum height alone can collapse its intrinsic window size. Native checks include the actual menu's hosted fitting size. Source-based light/dark comparison renders can be generated with `sh tools/mac-companion-acceptance/render-source.sh /absolute/new-preview-directory`. They use invented data, never execute a CLI and do not replace native acceptance or user visual review.

## Test and acceptance

```sh
cargo install --path . --locked --root /private/tmp/new-cli-prefix
KEDVIO_TEST_CLI=/private/tmp/new-cli-prefix/bin/kedvio sh scripts/mac/test.sh
```

Use a genuinely fresh prefix. The dependency-free native checks compile the same model/services as the app and run synthetic decoder, process, state and filesystem integrations. The cross-process instance check needs access to the OS user cache namespace; run it in a normal user session, not a sandbox that blocks that lookup. They are not a substitute for graphical acceptance. [Acceptance evidence and remaining gates](../../docs/evaluations/mac-companion/native-acceptance.md) distinguish those results.

The development identity is separate from future distribution. For a fresh test profile, pass an additional identity such as `com.kedvio.companion.test.example` to the build script. Public packaging, startup/login items, auto-update, provider accounts, additional IDE qualification and release publication are outside this app delivery.

CLI connection edits are drafts until **Inspect and use connection** succeeds. A failed or incompatible candidate preserves the selected executable and state directory; candidate discovery does not execute files. Settings also allows an explicit state directory for installations using a terminal-only `KEDVIO_ROOT`. Changing appearance does not change this connection.
