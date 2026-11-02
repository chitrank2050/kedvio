# Native Mac companion design

Status: written app design approved by the user on 2026-11-02. The user subsequently selected priorities 1–4 from the competitive review: optional native UI, comparative evidence, honest reporting and targeted AST/TOON evaluations. Broader integrations remain parked. The execution plan is [the approved execution plan](mac-companion-implementation.md).

## Goal and first complete workflow

Give a Kedvio user one native place to understand local context activity and produce a bounded workspace bundle. Success means the user can distinguish missing/partial/stale measurements, select a workspace, inspect its packed result, and explicitly export it without changing agent routing or installing a background service.

The [14-repository review](../../evaluations/mac-companion/competitive-review.md) supports a focused context companion. Provider quotas, account switching and broad spend dashboards are already well served elsewhere and require data/permissions that Kedvio's current aggregate exports do not provide.

## Scope

- A menu-bar item and native popover with overview, freshness/coverage, manual refresh, diagnostics and dashboard actions.
- A workspace sheet for directory selection, estimated token budget, output format, progress, preview and explicit export/copy.
- A CLI/root selection screen and clear compatibility/error states.
- Local preferences only: selected executable/root, display preferences and user-chosen refresh behavior. No workspace content, source logs or credentials in preferences or application logs.

No app-side tool installation/repair, provider sign-in, quota scraping, transcript ingestion, process-list polling, model calls, login item, outbound analytics, automatic updater, HTTP listener or proxy is included. Existing CLI commands remain available through their documented routes. Additional IDE support and AST/TOON adoption keep their existing decisions.

## Native architecture and packaging

Use SwiftUI/AppKit/Foundation in `apps/kedvio-bar`, built as a Swift package and staged into a development `.app` bundle by a repository script. Use system frameworks and no Node project or third-party UI runtime. Choose the installed Swift toolchain during implementation and record it in acceptance evidence.

Propose macOS 14+ on Apple Silicon for the first app, matching the current CLI target. The populated test Mac is newer; compilation/deployment-target checks alone do not qualify every behavior on macOS 14. Record minimum-OS evidence and limitations before a stable support claim. Intel and Linux app packaging are outside this delivery.

Separate native views, typed report decoders, process execution, local preferences and workspace job/export ownership. Views receive state snapshots and submit actions; they do not run CLI commands or parse raw private state themselves. Perform child I/O, decoding and filesystem work off the main UI execution context. The app has no service process beyond short-lived explicitly owned CLI work.

Development identity and preferences must be separate from a future distributed app, allowing isolated acceptance without importing normal user settings. Initial acceptance uses an ad-hoc development bundle. Release versioning, signing/notarization and update policy require later pipeline review; this design creates no release or distribution action.

## CLI trust and data boundary

Use a user-selected absolute executable and explicit Kedvio root. Resolve the default macOS root consistently with `KedvioPaths`; allow the user to override it. Do not silently select whichever `kedvio` happens to occur first in an inherited PATH. Execute passive queries using argument arrays and a small environment containing the necessary OS metadata plus the selected root, without provider credentials.

Probe version and report capabilities for the selected executable. A `0.3.2` version string alone is insufficient because published and development binaries differ. Re-probe when the selected executable changes. Missing flags, malformed reports and unknown required shapes are visible compatibility states; they never become plausible zeros. Do not automatically download a replacement.

Use `savings --json` through an explicitly qualified legacy-shape decoder and `savings --cache --json` through schema-1/metric validation. Ignore additional optional fields, preserve nulls and reject unknown required schemas/status meanings. Counts must preserve the full unsigned integer range; currency estimates remain decimal values with their assumptions. Never reinterpret token categories or add observations across clients.

Private transcript snapshots, checkpoints, deduplication keys and raw client logs are not app inputs. Passive reporting does not pass `--cache-root`, `--include-rtk` or a pricing profile. Normal report locks can be created, but ledger contents/legacy files are not migrated by passive reads. Opening the app enables no recording or transcript consent.

## Overview and refresh states

The menu item uses the Kedvio name/status affordance; it does not imply a live context-window meter. The popover separates ordinary estimates from Codex/Claude cache reports. Each client shows consent/availability, known counts or unavailable values, covered cache-read input share, partial coverage and the last successful collection time where available.

Freshness concerns the collected snapshot, not source event times or a current provider session. Disabled consent can coexist with retained historical counts. Missing, known zero, partial, unavailable and stale are distinct states. A failed refresh can retain last-good values only with a visible stale/error label. Errors from one source must not erase a successfully decoded independent report.

Provide an explicit refresh action. Proposed automatic cadence is 60 seconds while the app is open, paused during sleep; refresh on wake without overlapping a pending query. Make automatic refresh switchable and allow manual-only operation. This refresh reads existing reports; it does not make transcript ingestion automatic or manufacture new observations.

A first-run/empty state explains the available data and existing consent commands. It offers workspace packing as an immediately usable action without requiring usage collection. The first app does not enable consent on the user's behalf or convert missing counts into a success gauge.

## Workspace packing

The user selects a directory, a positive estimated token budget and XML, Markdown or JSON before starting a job. Propose XML as the default and 32,000 estimated tokens as the initial editable budget. Label the CLI's estimate as approximate; this is not an exact model-tokenizer/window guarantee. Keep credential redaction enabled with no app-side disable switch in the first delivery.

Use the existing `pack` implementation for traversal, ignores, redaction, compaction, escaping and budget validation. There is no Swift reimplementation of TOON, outlines or emitters. Reject workspace selections containing Kedvio/application state or the app's staging area so a broad selection cannot bundle its own state/output. This restriction is an app boundary; it does not alter CLI behavior.

Generate into a unique app-owned private staging directory, outside the accepted workspace. Do not write to the final user destination during generation. Display operation state and cancellation; only a successful, validated child result becomes previewable/exportable. A failed, timed-out, oversized or canceled job has no export action and cannot change an existing destination.

Preview the selected format as plain text, without executing HTML/Markdown content. A bounded preview clearly states when it is partial; export/copy always uses the full successfully staged artifact, never that truncated view. Show format, serialized byte size and the requested CLI-validated estimated budget without inventing per-file or source-attribution metadata absent from that format.

Copy to clipboard and save/export are separate deliberate actions. Before replacing an existing file, obtain the normal concrete overwrite decision. Commit through an atomic destination replacement on the destination filesystem, with checked temporary-file permissions and cleanup. Cancellation before this commit preserves the destination; after a successful commit, report completion instead of implying rollback. Reap the owned job before removing its staging directory.

Forget staged content when the job is replaced, canceled, dismissed or the app quits. Preserve only files the user explicitly exported. Retention/crash-cleanup tests must restrict cleanup to app-owned staging entries; never clean arbitrary user paths.

## Diagnostics and terminal launch

Run `doctor --json` only on a diagnostics action after its fields, filesystem reads and child behavior are qualified for the app. The current human-readable `status` output is not a machine API. Detected/configured/healthy tool states do not establish authentication, an active client or native compatibility beyond recorded acceptance scopes.

The dashboard action uses the same executable and root in a visible terminal. Treat terminal launch separately from passive argument-array queries: any required terminal command must quote literal paths/root safely and be tested with spaces, quotes, newlines and shell metacharacters. Opening the terminal may require a user-initiated macOS permission; never request it in the background. Do not install a shell-profile block or persist an execution wrapper to implement this action.

After a successful handoff, that interactive dashboard belongs to the user's terminal and has an independent lifetime. Quitting the companion must not terminate it. App-owned report, packing, diagnostics and pending launch jobs remain subject to bounded cleanup; distinguish those ownership classes explicitly in tests.

Diagnostics and terminal launch must not automatically run setup, repair, consent changes or new provider requests. Results stay local; any future export of diagnostic details needs an explicit preview/redaction policy.

## Process and resource contract

Proposed acceptance bounds, to be tested rather than advertised as measured performance:

- One refresh generation at a time, with a 10-second deadline per report query and 2 MiB stdout cap.
- One workspace job at a time, with a 60-second generation deadline and 2 MiB serialized artifact cap. Validate the budget against that artifact ceiling; expose a clear limit rather than silently truncate.
- A 30-second diagnostics deadline and 2 MiB output cap. Bound stderr separately to 32 KiB and show controlled errors without logging source content.
- On cancellation/deadline/quit, request termination, allow at most two seconds for shutdown, then stop only processes proven to belong to that job. Establish/test ownership of any process group or descendants before relying on group termination. Never kill by executable name or an unverified recycled PID.

Read stdout/stderr concurrently so a full pipe cannot deadlock the UI. Use a job generation token so an older result cannot overwrite newer state or export after cancellation. Await process completion and validate artifacts before success. Temporary output, stale results and process handles remain owned by their originating job.

The caps are limits of this app, not claims that every CLI workspace fits them. Large jobs receive a clear error and can use the existing CLI directly. Measure idle memory, refresh memory/latency, energy and total installed footprint—including any additional managed components—before setting performance promises. The first passive app needs no new managed runtimes.

## Acceptance and approval

Test native decoding against synthetic missing/empty/zero/partial/corrupt/future-schema exports, wide counts, signed estimates, extra fields and incompatible executables. Test one-client failure, stale retention, sleep/wake, concurrent refresh attempts and all process failure/ownership boundaries. A fake executable must prove that inherited provider credentials are absent.

Test workspace grants, state/staging exclusion, redaction and original-format fixtures, all three formats, budget/size/deadline failures, permission errors, hostile filenames, partial preview, full copy/export, existing-destination preservation and cancellation around the commit boundary. Test crash cleanup without touching foreign directories.

Use a fresh isolated CLI install and app identity on this Mac for native menu/popover, keyboard/VoiceOver, light/dark/reduced-motion, dialogs, terminal launch, fresh-state behavior and quit with no owned CLI child left. Do not import the normal profiles or private transcripts to make empty states look populated.

The UI is separately built and explicitly launched; ordinary CLI installation and commands must remain usable without it. Opening it changes neither metrics nor transcript consent. Experimental AST/TOON evaluation is not permission to convert production bundles or add production dependencies.

The written design is approved. Review the linked implementation plan before implementing the complete workflow in coherent commits within one app PR. No prototype, dependencies or app source are created by this design draft.
