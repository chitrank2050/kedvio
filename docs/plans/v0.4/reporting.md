# Cache telemetry reporting

Implement the agreed reporting contract in this feature PR. Source data remains separately consented and client-specific. Reports read private aggregate snapshots only; an optional explicit root requests one bounded refresh. No automatic private-directory discovery.

1. Add counts/coverage reporting and `savings --cache` JSON/text. Preserve ordinary savings output. Reject unsupported filters rather than silently ignoring them. Report covered token share, unknown versus zero, conflicts, refresh/backlog, and unavailable source intervals/model attribution.
2. Add explicit offline pricing assumptions with decimal USD rates per million input/read/write tokens, model/provider/date and TTL/tier scope. Calculate checked fixed-point baseline minus observed input cost, including negative estimates; missing counts leave money unavailable. Assumptions apply to all selected observations and are displayed, never inferred. No compression-total addition or billing claim.
3. Dashboard reads both aggregate snapshots and renders separate client cache shares, consent and coverage; no source refresh on repaint. Add tests for consent isolation, partial denominators, unknown/zero, failures, strict profiles, signed arithmetic, compatibility and headless rendering.
4. Run repository quality gates, independent branch review, clean installation on this Mac and installed-binary acceptance with isolated synthetic client homes and the verified stable artifact. Commit in coherent code steps; no version/changelog edits.

Ruling: observation interval and model identity are unavailable in existing snapshots. Do not reinterpret consent/refresh timestamps as source event times. Reject time filters and require explicit whole-selection pricing assumptions. Cost: model-specific automatic pricing remains unavailable.

## Validation and decisions

- Counts, pricing and dashboard slices passed the required formatting, Clippy, test and documentation gates. Final full suite: 515 passed, 2 ignored. Rust 1.88.0 locked all-target check passed.
- Independent whole-branch review found no concrete bugs/regressions. It did not rerun local acceptance.
- Fresh release installation: `cargo install --path . --locked --offline --root <fresh-prefix>`. The installed binary and installation metadata hashes are recorded in `tools/transcript-acceptance/result.json`; the candidate version remains pipeline-owned 0.3.2.
- Installed Codex 0.160.0 and Claude Code 2.1.285 passed native-envelope and cache-report acceptance using newly created client homes and a non-forwarding loopback fixture. Ordinary savings, outline, map and pack matched the checksum-verified published v0.3.2 artifact. No private sessions or client configurations were used.
- Interactive installed-binary dashboard smoke test passed in a 140×40 terminal with isolated fixture state/RTK database: separate 53.3% Codex and 33.3% Claude shares, unavailable cache USD, and clean `q` exit. Headless tests verify snapshot preservation after the source directory is removed.
- Ruling: absent cache writes remain unknown; an explicitly reported zero remains known. Local acceptance corrected a harness expectation that conflated them. User-assumed zero writes are allowed only through a displayed pricing profile and never alter observed counts.
- Ruling: the local 1Password signing agent failed after all commit hooks passed; implementation commits use per-command unsigned commits, preserving signing configuration. GitHub release/distribution, version and changelog controls are unchanged.

Limitations: source event intervals/model attribution are unavailable in existing snapshots; no filtering or inferred pricing fills that gap. Reports are best-effort observed usage, not a complete billing ledger, request hit rate or savings attributed to Kedvio. Real-provider cache behavior, subscription accounting and broader client/version workflows remain unqualified.
