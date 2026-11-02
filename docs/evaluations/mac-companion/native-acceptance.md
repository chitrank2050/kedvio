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

Build a fresh test bundle with `scripts/mac/build-app.sh <new-absolute.app> com.kedvio.companion.test.<unique>` and use an isolated CLI prefix and test preferences/state. `tools/mac-companion-acceptance/run.py` checks packaging, signature and bounded process startup only. Its receipt explicitly excludes graphical interaction and minimum-OS/energy qualification.

Independent review completed and reproduced findings were fixed. Before stable native qualification, finish the outstanding native interactions above on the final candidate and resolve failures. Measure idle/refresh latency, memory and energy before making performance promises. Signing/notarization, official release-artifact verification and public distribution remain separate, explicitly authorized gates. No release/version/CHANGELOG change is included here.
