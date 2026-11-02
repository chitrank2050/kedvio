# Optional Kedvio Mac companion

A native menu-bar companion for local reports and explicit workspace packing. The CLI works independently; ordinary Kedvio installation does not install or launch this app.

## Build and open

On Apple Silicon with the Swift toolchain and macOS 14 SDK or newer:

```sh
sh scripts/mac/build-app.sh /private/tmp/Kedvio-Dev.app
open /private/tmp/Kedvio-Dev.app
```

Choose a fresh output path; the script refuses to replace an existing bundle. This is an ad-hoc development build, not a signed/notarized distribution. SwiftPM's `Package.swift` is also available for development; the scripts use `swiftc` directly so the installed Command Line Tools do not require XCTest or full Xcode. No package dependencies are fetched.

First launch asks for an absolute installed Kedvio executable and its state root. Choose a trusted binary: the app executes that selection. It does not download or repair it. `open /private/tmp/Kedvio-Dev.app --args --workspace` opens the workspace window directly; `--settings` opens setup. Otherwise the menu-bar item provides actions.

## Workspace packing

Select a directory, XML/Markdown/JSON format and a positive estimated token budget. The initial budget is 32,000; the app supports at most 524,288 estimated tokens and a 2 MiB serialized artifact. Larger jobs can use the CLI directly. Credential screening remains enabled, but is bounded pattern detection, so inspect output before sharing.

Packing uses existing CLI traversal, lexical compaction and fail-closed budgeting. JSON and other data retain their original format. The app does not enable experimental AST/TOON modes. Workspaces containing app/Kedvio state or staging are rejected.

Results stay in private staging. The plain-text preview is capped at 64 KiB; Copy and Export use the full artifact. Export asks for a destination and overwrite choice, then atomically replaces it. Cancellation before the commit preserves an existing destination; a completed commit remains completed. Dismissing a job or quitting removes its owned staging; startup cleans only recognized abandoned staging entries. Clipboard contents and explicitly exported files remain under your control.

## Reports and diagnostics

Refresh reads aggregate CLI exports only. Manual-only refresh is the initial setting; automatic 60-second refresh is optional and pauses during sleep. Opening the app enables neither ordinary metrics nor transcript ingestion. It never opens raw transcripts or silently acquires provider credentials.

Estimated command-output reduction and observed covered cache-read input share are separate. Unknown, known zero, consent-off, partial and stale results remain distinct. Neither metric is a live quota/context-window gauge or verified invoice saving. Displayed costs retain the CLI's stated assumptions.

Diagnostics is manual and inspects the selected installation through `doctor --json`. Detection is not authentication or native-client qualification. Dashboard explicitly opens a terminal and may trigger macOS Automation permission; the interactive terminal survives companion quit. No shell profile is changed.

## Test and acceptance

```sh
cargo install --path . --locked --root /private/tmp/new-cli-prefix
KEDVIO_TEST_CLI=/private/tmp/new-cli-prefix/bin/kedvio sh scripts/mac/test.sh
```

Use a genuinely fresh prefix. The dependency-free native checks compile the same model/services as the app and run synthetic decoder, process, state and filesystem integrations. They are not a substitute for graphical acceptance. [Acceptance evidence and remaining gates](../../docs/evaluations/mac-companion/native-acceptance.md) distinguish those results.

The development identity is separate from future distribution. For a fresh test profile, pass an additional identity such as `com.kedvio.companion.test.example` to the build script. Public packaging, startup/login items, auto-update, provider accounts, additional IDE qualification and release publication are outside this app delivery.
