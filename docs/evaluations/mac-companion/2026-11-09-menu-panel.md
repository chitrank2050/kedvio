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

## Wider panel follow-up

The user approved a Headroom-informed revision after inspecting its installed
Home, Optimize, Activity, Addons and Settings screens. Docs opens externally.
The useful reference was its consistent, wide menu layout and persistent
navigation, rather than its trial messaging or optimization claims.

The revised native candidate uses a 760 × 600 point maximum panel, an 82-point
navigation rail, side-by-side summary cards and all five grouped client rows.
Smaller or shorter displays use a compact horizontal navigation strip. Task
bodies scroll; review actions remain outside their scroll region. Navigation is
disabled during review, and Pack remains the only separate window destination.
One native backdrop supports the shared shell; reading surfaces remain opaque.

Independent review identified rail overflow on short displays and sizing that
followed the pointer across displays. Both were fixed: the rail requires at least
560 points of height and width, its intrinsic height is tested, and a scoped
AppKit observer now follows the host window's display. Re-review found no further
important source-level issue. Constrained root sizing, retained setup, reviewed
operations and single-instance checks passed in the native suite with zero
failures. Rust formatting, Clippy, docs and 579 tests passed, with 2 ignored.
Loopback fixture tests and lock subprocesses needed execution outside the sandbox;
the initial restricted runs did not pass and are not counted as acceptance.

A fresh CLI was installed at
`/private/tmp/kedvio-wide-panel-20261109/cli/bin/kedvio`, version 0.3.2, SHA256
`25c2ae52757a67202c2b266a849cd93c739e7058e91438da29b2f475fdbfe295`.
Its hash matches the preceding clean-install candidate whose XML, Markdown, JSON
and failed-budget behavior was compared with the checksum-verified stable
artifact. The Rust source is unchanged by this UI revision.

Final test identity: `com.kedvio.companion.test.widefinal20261109`, with a fresh
synthetic home/state under `/private/tmp/kedvio-wide-panel-20261109/final-home`.
The previous owned test process was stopped before launch. The test app executable
SHA256 is `f83ff26ceb30e2f7be2895ed1d3e74b5ae5244e8ac0948a01931596e25f6a362`
and its size is 3,057,808 bytes; no package dependency or web runtime was added. One incidental
process sample showed 103,456 KiB RSS and 0.0% CPU, with no child process after
refresh; this is not paired resource qualification.

Native inspection returned the preliminary setup accessibility tree, then timed
out. With explicit user authorization, a window-only capture of the final
candidate showed Overview at 760 × 600 points, an unclipped navigation footer,
side-by-side cards and a scrolling client list. The capture is local temporary
evidence, not a committed image. Settings was captured in dark and light appearances. A later successful native
attachment confirmed the five-client integration list, inline Codex controls,
Measurements navigation and Diagnostics. A light-appearance bundled-core review
showed the complete long paths and fixed Cancel/Apply controls; navigation was
disabled during review. Cancel returned to Settings, then navigation returned to
Overview. Apply was never selected. Attempting a terminal-link review with this
unmanaged test CLI produced the core's ownership/path-boundary error in the
operation banner; no terminal link was created.

Compact review rendering, keyboard traversal, multiple displays and backdrop
contrast remain visual acceptance gates; intrinsic-size assertions alone do not
prove them. The final app was left running on Overview. These checks establish
functionality and observed layout, not user approval of the final aesthetics.
