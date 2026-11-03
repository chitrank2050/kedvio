# Native companion acceptance

Date: 2026-11-02. Status: **implementation candidate; core graphical flows exercised, broader qualification pending**. Independent code review completed and its material findings were fixed with regression tests. Do not promote this record to stable native qualification or public distribution.

## Passed local checks

- Fresh CLI install into a new disposable prefix; no normal executable or client configuration was replaced.
- Direct system Swift build targeting arm64 macOS 14.0, using Swift 6.4 / macOS 27 SDK. This newer Mac does not prove minimum-OS support.
- Twenty-one dependency-free native check groups cover report decoding (wide counts/nulls/schema/signed decimal assumptions), literal arguments and filtered environment, concurrent bounded pipes, timeout/cancellation/owned-descendant cleanup, protected workspaces, atomic export, symlinks and destination preservation, artifact/encoding caps, write permission failures, bounded preview/full artifact, recognized crash cleanup/instance locking, export commit cancellation and stale-generation/queued-wake behavior.
- Fresh CLI integration exercises all three pack formats, supported credential redaction, exact original JSON, unsatisfiable budget failure, staging cleanup and both report boundaries using invented state.
- The initial full Rust suite passed 552 tests with two ignored. Formatting, warnings-denied Clippy and rustdoc passed. Research checks and final exact-artifact results are recorded separately.

XCTest and Swift Testing are unavailable in this Command Line Tools SDK. `scripts/mac/test.sh` explicitly compiles and enumerates native checks instead of claiming a `swift test` pass. The test executable uses the same service/model sources. SwiftPM's default backend also emits missing full-Xcode library search-path warnings; the development build uses direct `swiftc` rather than the deprecated native backend.

## Native observations and blockers

The isolated ad-hoc development identity `com.kedvio.companion.test.november02` was launched with an explicit synthetic CLI/root selection. Computer Use returned one accessibility tree for “Kedvio workspace”, showing folder selection, XML format, editable 32,000 budget, disabled Pack before folder selection, and the empty preview state. This establishes that the initial workspace window rendered for that build.

The initial automation connection subsequently failed and the user reported no visible test window. Testing resumed with a fresh isolated build, `com.kedvio.companion.test.nativefinal02`; exact artifact and export hashes are recorded in [the native validation receipt](native-validation.json). Native controls and screenshots exercised setup, manual overview refresh, diagnostics, workspace selection, JSON/Markdown preview, export, overwrite cancellation, impossible-budget failure, slow-job cancellation and successful recovery. An earlier isolated candidate also exercised XML preview/export and copy. Native testing exposed incorrect child exit-code decoding and delayed invalidation of pack settings; both now have regression coverage and fixes.

The user confirmed that clicking Dashboard opened a visible dashboard in Terminal. This is user-observed evidence: Computer Use policy blocked Terminal inspection, and no alternate inspection route was used. Quit was invoked; a subsequent automation state read launched a new process, so that read is not evidence of a quit hang. Staging cleanup and preservation of the exported synthetic bundle were checked separately.

VoiceOver narration, light appearance/reduced-motion variants, actual sleep/wake, minimum-OS runtime, quiet menu-bar popover interaction, adversarial Terminal paths and sustained idle/energy behavior remain unqualified. Model/service checks do not close those native gates. This candidate remains draft delivery material rather than stable native qualification.

The first reviewer found the research-only Unicode slicing bug; exact signatures now have a failing-before/fixed-after regression. Its review stopped at a provider usage limit. A replacement reviewer completed the code review and independently ran 18 then-existing native groups, six comparison controls and two follow-up controls. It reproduced one material defect: exporting into staging allowed cleanup to delete an explicit export. Direct and symlink-parent destination tests now fail before the containment guard and pass after it. The comparator's normalized-newline observation was also corrected with a CRLF failing-before/fixed-after test. The replacement review confirmed no other material defect in the checked paths; it did not certify graphical or system acceptance.

## Reproduction and completion gates

Build a fresh test bundle with `scripts/mac/build-app.sh <new-absolute.app> com.kedvio.companion.test.<unique> /absolute/trusted/kedvio` and use an isolated CLI prefix and test preferences/state. `tools/mac-companion-acceptance/run.py` checks packaging, signature and bounded process startup only. Its receipt explicitly excludes graphical interaction and minimum-OS/energy qualification.

Independent review completed and reproduced findings were fixed. Before stable native qualification, finish the outstanding native interactions above on the final candidate and resolve failures. Measure idle/refresh latency, memory and energy before making performance promises. Signing/notarization, official release-artifact verification and public distribution remain separate, explicitly authorized gates. No release/version/CHANGELOG change is included here.

## Revised control-center acceptance (2026-11-03)

The revised implementation adds workspace-independent Dashboard, native reviewed integration controls, bundled engine bootstrap into a durable root, an explicit user-local terminal link and authenticated operation history. A fresh isolated CLI and matching ad-hoc bundle were built without replacing the normal cargo CLI or changing normal client profiles. The core remains version 0.3.2; this work belongs to the v0.4.0 milestone, with versions and CHANGELOG owned by the release pipeline.

The pre-review Rust run passed 578 tests with two ignored across 68 suites. All 33 native check groups passed, including app-first bootstrap surviving app removal, workspace-free controls with consent unchanged, cooperative management quit before/after commit, metadata-only executable candidates and packaged seed hash checks. These checks exercise shared services, not graphical controls.

A real clean OpenCode catalog setup completed Python, Node, MarkItDown, Context7, Serena, Codebase Memory, RTK and client setup in an invented HOME/root. An earlier synthetic Codex attempt returned partial at its missing native-client prerequisite and exposed stray stdout. The corrected implementation rejects a missing selected Claude/Codex executable before downloads and reserves stdout for JSON. The successful OpenCode run does not qualify native Claude/Codex marketplace installation.

The process harness verified signature, bounded startup, repeated-launch exclusion and owned-process reap. Before the final visible launch, the inventory contained no earlier test bundle processes. The user confirmed **Dashboard visible without workspace; one menu-bar icon**. Native automation still returned “native pipe closed”; no alternate graphical inspection was used. Historical pack/export/Terminal observations above remain historical, not proof that every revised control was clicked in this final build.

Minimum macOS 14 runtime, accessibility/appearance variants, actual sleep/wake and sustained energy behavior remain unqualified. Broader native-client expansion remains parked. The [final completion receipt](control-center-completion.json) records matching CLI/seed/app hashes, 579 passing Rust tests with two ignored, all 33 native check groups and the independent review fix pass; no public-distribution readiness is claimed.

The independent review’s two Important findings have regression fixes: native plugin children now have bounded capture/timeout/cancellation, and ordinary management connections reject app-bundle/staging executable or root paths, including executable aliases. The subsequently fixed Minor concerned same-ID launches with different inherited `TMPDIR` values; see the follow-up below.

## Instance-lock follow-up (2026-11-03)

The default instance lock now uses `_CS_DARWIN_USER_CACHE_DIR`, independently of inherited `TMPDIR`, synthetic `HOME` and the selected core root. The temp-directory variant was rejected after the regression exposed its environment fallback when system lookup fails; [Apple’s libc source](https://github.com/apple-oss-distributions/Libc/blob/main/gen/confstr.c) confirms that fallback. The cache-directory query has no environment fallback: unavailable or unsafe storage fails closed. Owner/permission/type checks cover the directory descriptor and lock file; the lock is opened relative to that descriptor without following a final symlink. Explicit directory injection remains for isolated tests.

The new cross-process regression first observed an incorrectly successful second acquisition. It now requires the second process to report contention despite different TMPDIR/HOME/root values, then verifies acquisition after the first process releases its lock. Unsafe directory/symlink cases preserve the foreign target. [Exact follow-up evidence](instance-lock-validation.json) records native checks and same-bundle launches with different temporary directories. These checks require the OS user cache lookup to be available and do not claim new graphical acceptance. Replacing an already-running older build still requires retiring that known owned test process; the new namespace cannot retroactively lock an older process.

## Native interface redesign (2026-11-03)

The approved redesign replaces the form-heavy presentation with an Overview, grouped client integrations, adaptive workspace controls, scrolling settings and a compact menu summary. It retains the shared Rust inspection/review/apply boundary and independent measurement consent. A failed follow-up inspection does not hide the latest operation ID, committed steps or recovery message. Sidebar navigation preserves workspace work; explicit discard and existing context-change/quit cleanup remain available.

Visual research used published screenshots from [ExtraHeadroom](https://github.com/gglucass/headroom-desktop), [CodexBar](https://github.com/steipete/CodexBar), [OpenUsage](https://github.com/robinebers/openusage), [CC Switch](https://github.com/farion1231/cc-switch) and [CodeBurn](https://github.com/getagentseal/codeburn). These informed hierarchy, grouping and progressive detail; their code, artwork and unsupported provider metrics were not incorporated.

Source review checks native controls, reduced-motion/transparency alternatives, bounded grants and preserved safety states. It does not establish visual quality or accessibility acceptance. Graphical acceptance on the final redesigned build remains pending: minimum-size/resizing, long paths, scrolling, keyboard focus, VoiceOver, appearance/contrast settings, sheet interaction and menu-panel behavior. The native automation pipe remains unavailable; no alternate graphical inspection method is used. Earlier UI observations above do not qualify this redesign.

The [redesign validation receipt](ui-redesign-validation.json) records the final app/CLI hashes, 35 passing native groups, 579 passing Rust tests with two ignored, formatting/lint checks and the startup harness. Source review found no outstanding issues after the recovery-details fix. These results do not close the graphical gates above.

## Useful menu and lightweight implementation follow-up (2026-11-03)

The revised menu presents recorded output reduction, cache coverage, consent/freshness and grouped integration configuration directly. Client rows target their expanded section; packing and Settings have direct destinations, with Show dashboard secondary. Overview removes the redundant connection panel and boxed integration summary. All configuration mutations retain their existing review/apply path. Repeated client selection creates a new navigation request rather than relying on a changed client name.

Manual refresh now schedules no periodic report timer. Automatic refresh owns one tolerant timer while awake and rechecks its state before each callback; sleep, disable and shutdown invalidate it. No UI/runtime dependency, continuous animation or provider polling was added. The deferred separate-repository evaluation is recorded in the roadmap; it does not authorize migration.

The [exact validation receipt](useful-menu-validation.json) records 36 passing native groups, 579 Rust tests with two ignored, formatting/lint/doc checks, fresh matching CLI/app hashes, independent review and startup/duplicate-instance checks. The uncompressed ad-hoc bundle including the CLI is 8,625,522 bytes (about 8.2 MiB). Five process samples over 25 seconds showed RSS 125,408–127,648 KiB, sampled CPU 0–0.8%, and no direct child processes at the end. These are short, machine-load-dependent observations, not sustained energy/wakeup or refresh-latency qualification.

Native automation resumed for this candidate. Actual dark-appearance Overview, targeted Codex expansion, the enable-review sheet with exact synthetic effect paths, cancellation without Apply, workspace empty state and return navigation were observed. No normal client profile was modified. Menu-popover interaction, light appearance, VoiceOver, minimum-size/resizing and a complete pack/export run remain unperformed on this exact build. Earlier pipe failures remain historical evidence; neither the model checks nor these limited native observations certify full graphical acceptance.

## Visual mismatch and collapsed-menu correction (2026-11-03)

The user rejected the previous implementation as visually unlike the approved mockups. Actual native inspection reproduced a 720×20-pixel menu strip even though its accessibility tree contained the controls. The window-style menu sized a ScrollView with only a maximum height; a standalone AppKit fitting-size control reproduced 360×16 points, versus 360×600 with an explicit preferred size. Previous model/service passes did not catch this defect and did not establish visual readiness.

The corrected menu has a fixed header/footer, a scrolling middle and an explicit window size. The test runner now compiles the actual menu and shared view components and measures NSHostingView fitting size. Empty cache states are condensed and additional clients remain accessible in More clients. Main-window styling now uses mint selection, a tinted navigation material, a compact brand, client glyphs, consistent coverage bars and clearer metric grouping. No UI dependency or continuous animation was added.

Native inspection of intermediate candidate VisualCorrection02 observed the full-height corrected menu and dark main window. Later styling refinements have final-source light/dark component previews and exact final06 build/startup checks; these forms of evidence are distinct. The [correction receipt](visual-correction-validation.json) records provenance, 37 passing native groups, 579 Rust tests with two ignored and the root-cause reproduction. User visual approval remains open; do not promote this evidence to full UI acceptance.

For comparison, [Overview light](previews/overview-light-sample.png), [Overview dark](previews/overview-dark-sample.png), [menu light](previews/menu-light-sample.png) and [menu dark](previews/menu-dark-sample.png) are offscreen renders of actual SwiftUI source with invented sample data. Reproduce with `sh tools/mac-companion-acceptance/render-source.sh /absolute/new-preview-directory`. These omit native window chrome and do not certify platform materials/glyphs, live popover interaction, accessibility or minimum-window behavior. The running app follows system appearance and reports actual unknown/consent-off states rather than adopting the sample values.
