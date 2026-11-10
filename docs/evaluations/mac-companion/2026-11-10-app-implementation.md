# Native app implementation acceptance — November 10, 2026

This record tracks implementation of the approved Mac app specification; it does not qualify the full redesigned app before the remaining tasks pass.

## Validated connection selection

- Fresh CLI prefix: `/private/tmp/kedvio-app-20261110/cli`, installed offline from the locked workspace using `cargo install --offline --path . --locked --root ...`.
- Executable: `.../cli/bin/kedvio`, version `0.3.2`, SHA-256 `25c2ae52757a67202c2b266a849cd93c739e7058e91438da29b2f475fdbfe295`. This matches the preceding clean candidate whose behavior was compared against the checksum-verified published stable artifact; no new stable-compatibility claim is inferred from Swift changes.
- Native regression checks use that installed executable with fresh temporary state/home and isolated preferences, not `target/debug`. They cover successful selection, failed/malformed selection preserving the previous connection, saved/environment/default state-root precedence, out-of-order selection, busy operations, shutdown cancellation, metadata-only discovery and rejection of app-bundle paths before execution.
- RED: missing connection APIs, then shutdown did not cancel inspection and unsafe-location fixture executed before rejection. GREEN: native checks report zero failures after corrections. Existing app-first bootstrap and sleep/wake checks also pass.
- Rust gates: format and Clippy clean, 579 tests passed with two ignored, documentation built without warnings. Swift format and diff checks pass.
- A fresh isolated development bundle (executable SHA-256 `da18939c769e802e6703b3b878405eedb6d46b98f0bcf629b8352c5e309ec1b9`) was built at `/private/tmp/kedvio-app-20261110/Connection-Final.app`. This checkpoint does not claim graphical acceptance of the future four-destination design; that begins with its native shell implementation.
- A compiler constraint required distinct filenames: model `ConnectionCandidate.swift`, service `ConnectionSelection.swift`. No new package dependency, normal client-config change or provider request was introduced.
