# Menu-first navigation acceptance — 2026-11-09

The user approved moving routine use into the menu panel, with a separate window
only for packing. This changes presentation and routing, not the Rust services,
measurement consent or client configuration contract.

## Implemented behavior

- Ordinary launch and application reopen create no standalone browsing window.
- Overview, client controls, detailed measurements, Settings, Diagnostics and
  resumable setup are panel destinations. Back returns to the client list or home.
- Reviews replace panel content inline. Effects scroll; Cancel and explicit Apply
  stay outside that scroll region. Expiry regeneration remains supported.
- App-owned navigation, setup and access drafts outlive the transient panel.
  Reappearing content reconciles a completed operation against its review ID.
- Pack context lazily creates a retained editor window; subsequent requests reuse
  it. The menu closes when opening Pack.
- The panel is 400 points wide and at most 640 points tall, bounded by the screen.
  The previous full-window dashboard/sidebar wrappers were removed. Detailed
  measurement reporting and operation history remain reachable in the panel.
- No menu-control dependency, web runtime, daemon or extra listener was added.

## Verification

The new routing assertion failed before implementation because routine routes had
no window classification. It now passes: Pack is the only window destination.
Native checks also exercise sizing across all routine pages, retained setup state,
existing review/apply safety and process lifecycle. The final native suite passed
with zero failures against the fresh installed CLI.

Required Rust gates passed: formatting, Clippy, documentation and 579 tests, with
2 ignored. Independent read-only source review found no important regressions in
panel state ownership, inline review, lazy window creation or explicit apply.

Clean installation command:

```sh
cargo install --offline --path . --locked --root /private/tmp/kedvio-panel-20261109/cli
KEDVIO_TEST_CLI=/private/tmp/kedvio-panel-20261109/cli/bin/kedvio sh scripts/mac/test.sh
```

The installed CLI is 0.3.2. It matched the previously checksum-verified published
v0.3.2 CLI on synthetic XML, Markdown and JSON packing. Both rejected an impossible
budget with empty stdout while preserving an existing destination.

On macOS 27.0.1 (26A434), native inspection of the panel candidate confirmed:

- Client shortcut → client controls → Back to list → Back to home, in one panel.
- Inline review contents and Escape cancellation, without applying configuration.
- Settings scrolling and an in-place Light → Dark appearance change.
- Setup replay, client/mechanism selection, skipping and a visible Resume setup.
- Measurement details and manual Diagnostics in the panel.
- Pack context creating the separate pack editor.

A duplicate launch with a different TMPDIR exited successfully while the owned
primary remained alive. Synthetic profiles were used; no normal client
configuration, conversation, clipboard or provider request was involved.

The preliminary candidate reused an earlier test bundle ID and therefore carried
app preferences across installations. The final candidate uses a unique test ID
and fresh home/state. The user confirmed that its first-run setup appears inside
the panel and no main window opens. Native automation timed out attaching to that
unique ID; this last check is user-confirmed, not an automated graphical pass.

Final candidate identity: `com.kedvio.companion.test.panel20261109`.
Source: working tree after `ab1e4e9`, with the menu-first changes in this record.

| Artifact             | SHA256                                                             |
| -------------------- | ------------------------------------------------------------------ |
| Fresh installed CLI  | `25c2ae52757a67202c2b266a849cd93c739e7058e91438da29b2f475fdbfe295` |
| Final app executable | `38f5b4c7ced90b6aafa3a0ba13c59e1fa8f9788c14cdefb0ca979dedcd306d7a` |

Temporary binaries and evidence are under `/private/tmp/kedvio-panel-20261109`;
test/build logs are `/private/tmp/kedvio-panel-*.log`.

## Limits

Further visual polish remains user-directed work. Full accessibility, smaller
screen/state combinations, close/reopen during a real apply, minimum-OS runtime
and paired resource qualification remain broader acceptance gates. Session
retention has source/model coverage; the complete native dismissal/reopen matrix
has not been qualified here. This record does not approve merge or release.
