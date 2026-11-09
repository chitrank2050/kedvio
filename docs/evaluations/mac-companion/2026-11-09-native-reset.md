# Native reset implementation evidence — 2026-11-09

The candidate builds on the user's uncommitted native redesign. It remains a
development candidate in PR #31; this record does not approve merge or release.

## Changes and review

- Repaired stale navigation cases in native tests and render tooling; native
  checks now compile every product view.
- Applied appearance at the application level so the menu, sheets and retained
  main window inherit the same preference. Removed the extra workspace scene.
- Added window-owned setup progress, queued navigation during reviews, retained
  access drafts, resumable setup and operation-ID-qualified completion.
- Replaying completed setup starts a new selection instead of displaying an old
  success. Skipping setup leaves Overview usable without a workspace.
- Reused actual integration review controls inside setup. Opening the app or
  completing setup does not enable measurement.
- Shared readiness between Overview and menu; grouped measurements; restricted
  translucency to chrome while reading surfaces remain opaque.
- Corrected recovery navigation to Diagnostics. Reviews show expiry, generate a
  new plan preserving requested scope, and have no implicit Enter-to-Apply.
- Increased the menu's preferred height from 500 to 560 points after observing
  its optional-measurement note clipped. Smaller screens retain bounded scrolling.

An independent read-only review found the recovery callback and stale setup
completion issues; both were fixed. Its follow-up reported no actionable
regressions in those fixes, expiry/regeneration or review keyboard behavior.

Pack keeps its tested discard-on-draft-change behavior. Retaining a previous
staged artifact needs separate settings identity and export tests; it is deferred
in the design contract. Existing destination preservation is unchanged.

## Automated and installed checks

Host: macOS 27.0.1 (26A434), Apple Silicon. Deployment target metadata is 14.0;
this is not runtime qualification on macOS 14.

Fresh installation:

```sh
cargo install --offline --path . --locked --root /private/tmp/kedvio-native-reset-20261109/cli
KEDVIO_TEST_CLI=/private/tmp/kedvio-native-reset-20261109/cli/bin/kedvio sh scripts/mac/test.sh
```

The installed CLI reports `kedvio 0.3.2`. Native checks passed with zero failures,
including regeneration without apply, stale-review rejection, setup replay,
navigation, appearance, process lifecycle and existing configuration safety.
The native app also built with optimization and ad-hoc signing.

Rust gates passed: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`
(579 passed, 2 ignored), and `cargo doc --no-deps`.

The published v0.3.2 Apple Silicon archive was verified against its release SHA256:
`b19eb1c9b81d88519d735140b20f4385b0fe39161d19d582c09e90bce00c1484`.
Candidate and published binaries produced identical XML, Markdown and JSON for
the synthetic fixture, preserving nested JSON and scalar types. Both rejected a
one-token budget with empty stdout and preserved an existing output destination.

Binary provenance: working tree based on `c4bc882`, including the uncommitted
native changes described here. SHA256:

| Artifact                       | SHA256                                                             |
| ------------------------------ | ------------------------------------------------------------------ |
| Fresh installed CLI            | `25c2ae52757a67202c2b266a849cd93c739e7058e91438da29b2f475fdbfe295` |
| Published stable CLI           | `e1313ef9f762974e13c51161ec05dd1a9ec7683ea61440e5f8d99d9833b49ea0` |
| Final candidate app executable | `22cf1c3d379210f85da0d03850cb9da3879fd276ec86f1202e24764ec91d4a7d` |

## Native observations and remaining gates

The isolated test app used an explicit synthetic home, state directory and fresh
CLI path. Native inspection confirmed connection/client/mechanism setup screens,
review contents and Escape cancellation, resumable setup, workspace-free Overview,
light Settings, menu theme inheritance, manual Diagnostics and packing a generated
fixture with a complete preview. No normal client configuration was applied, no
provider request was made and no clipboard/export action was taken.

The startup harness confirmed that a duplicate launch with a different TMPDIR
exits while the owned primary remains alive, then reaped its owned process.
Its single startup RSS observation is not an idle or energy qualification.

The final menu-height/title correction compiled and passed native checks. Live
inspection of the corrected light menu confirmed the complete measurement note,
all three client shortcuts and the fixed footer are visible without clipping.
The complete accessibility/state matrix, paired resource
protocol and minimum-OS runtime qualification remain acceptance gates. Intermittent
native automation timeouts are recorded as a tooling limitation, not a UI pass.
Do not claim the complete visual design or lightweight targets are accepted yet.

Local logs and binaries are under `/private/tmp/kedvio-native-reset-20261109` and
`/private/tmp/kedvio-reset-*.log`; these are temporary evidence, not release assets.
