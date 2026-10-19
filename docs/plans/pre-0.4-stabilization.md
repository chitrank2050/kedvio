# Pre-0.4.0 stabilization

User authorized corrective maintenance before starting 0.4.0. Preserve published v0.3.0 artifacts; prepare 0.3.1 locally, without publishing or changing client configuration.

- [x] Upgrade affected TLS/ZIP dependencies and remove the unmaintained dashboard dependency. Verify archive and dashboard regressions and cargo-deny.
- [x] Align manifest/lockfile and test release tag/manifest/lockfile/binary version guards, including failure cases and recovery preservation.
- [x] Test optional release narrative composition and portable checksums. Update release documentation; leave changelog generation to the pipeline.
- [x] Verify packaging, security/license checks, release fixtures, minimum Rust version and all required quality gates.
- [x] Perform one independent final review; record remaining external acceptance requirements explicitly.

Ruling: prepare 0.3.1 rather than overwrite 0.3.0 — the tag and assets are already public. Publishing remains a separate final action.

Ruling: raise MSRV to 1.88 — patched ZIP and maintained Ratatui require it. Update CI with the contract; retaining 1.85 would misrepresent supported builds.

Ruling: reuse the current checkout — it contains the user's in-progress audit documentation, and continuing here preserves that reviewable work.

Ruling: allow the `collapsible_if` style lint — raising MSRV enables let-chain suggestions across existing nested guards. Avoid an unrelated repository-wide style rewrite; correctness lints remain enforced. Cost: new nested guards can retain the existing style.

Results: stable and Rust 1.88 each passed 451 tests with 2 ignored; fmt, Clippy and rustdoc are warning-free. cargo-deny passes with duplicate-transitive/unused-license policy warnings. Python release fixtures, recovery fixtures, packaging dry run, local candidate build, Homebrew audit, Actionlint, ShellCheck and Gitleaks passed. Demo rendered and visually checked.

Review: fixed the reproduced checksum receipt regression in recovery and publication. Reviewer rechecked the fix and found no remaining material issue.

Same-machine acceptance completed: 14 candidate commands, 9 isolated lifecycle tests, live requests to Serena/Context7/Codebase Memory, managed Python/Node/RTK and document conversion. Codebase Memory's stale socket was safely backed up and recovered; no index or client configuration changed. A fresh install/uninstall on a clean device remains an explicitly waived test condition, not a claimed result.

Completed: stabilization PR 5 merged; 0.3.1 published by run 39264731554; actual recovery run 39265703704 reused the original candidate and preserved assets/notes exactly. Published executable version and checksum verified; final Homebrew formula audited, installed and tested using the authenticated private-release download. Changelog generation remains pipeline-owned, with no manual CHANGELOG.md changes. See [readiness](../release/v0.3.1-readiness.md) for exact digests and explicit same-machine/private-distribution limitations. Ready to begin 0.4.0 planning.
