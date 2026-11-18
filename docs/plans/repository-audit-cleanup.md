# Repository audit and cleanup

**Historical record.** The approved November 12 CLI-only [release contract](../../PLAN.md) supersedes this document as a release authority. Preserve its original decisions/evidence below; its older requirements and checkboxes are not a second active plan.

Goal: resolve evidence-backed correctness defects before 0.4.0 work, remove verified leftovers, and hold public launch/package distribution until the committed PLAN.md is complete and the user explicitly authorizes public launch. GitHub Releases continue. TOON/AST experiments remain optional evaluations.

Execution: inline, preserving this checkout and user configuration. This audit itself does not publish a release or bump versions; GitHub Releases remain available through the normal process. Baseline: c07a8b6; 451 tests passed, 2 ignored; fmt/Clippy/rustdoc and cargo-deny passed, but those tests missed the defects below.

- [x] Distribution policy: allow GitHub Releases independently of plan completion; fail closed on public launch/package distribution until plan completion and authorization. Test both channels and missing/malformed policy. Record the user instruction in PLAN.md and maintainer guidance.
- [x] TOON correctness: reject heterogeneous/non-object rows, container siblings, nested values and unsafe headers; preserve scalar types and escaped string contents; decline duplicate keys and numbers whose lexemes change during parsing. Regression tests must reproduce the disappearing error/cursor/nested values before fixing. pack retains original-format data and does not adopt TOON.
- [x] Uninstall recovery: propagate Serena/Codebase Memory config-removal failures and preserve receipts/binaries. Retain runtimes and recovery state after any failed tool cleanup. Tests inject adapter failures and verify retained data.
- [x] Metrics fallback: remove automatic shared-temporary recording/import/reset. Unwritable state drops best-effort observations without affecting commands. Explicit two-ledger snapshots lock both files in path order, preserve both files and legitimate identical events, and perform no persistent import. Tests use temporary roots only; no host fallback access. Writes/pruning reject interrupted JSONL tails rather than creating interior corruption or silently dropping partial records.
- [x] Cleanup: preserve useful audit evidence, obsolete candidate metadata and unmerged/historical work. Remove only this task's verified generated archives and squash-equivalent merged branches after recording provenance. Do not remove managed tools, client configs, indexed projects or orphan-socket backups.
- [x] Verification: focused regressions, then fmt, warnings-denied Clippy, full tests, rustdoc, dependency/workflow/secret checks; one independent final review. Report unresolved limitations honestly.

Review focus: data preservation, partial uninstall failures, concurrent metrics writers, untrusted/shared fallback paths, and channel-specific release policy behavior.

Ruling: existing TOON hook optimization is bounded to validated flat scalar tables; this is a correctness repair, not adoption of a general lossless TOON format for pack.

Ruling: no blanket dead-code or history deletion. The two stabilization branches are tree-identical to their squash merges; other historical branches stay unless proven unnecessary. v2/metrics is already included in main despite being ahead of its remote-tracking branch.

Metrics decision: a private fallback plus crash-safe import would add a second persistent storage protocol for optional counters. Remove that unused complexity instead. The tradeoff is missing observations when the normal state directory cannot be written; metrics never promises complete telemetry. Existing shared `/tmp/kedvio-metrics.jsonl` data is left untouched and is not trusted or imported.

## Removed local candidate artifacts

These local acceptance builds were superseded by the published archive recorded in the readiness document. Their provenance is preserved below; neither was the published artifact.

- `dist/v0.3.1-candidate`: commit `2a26fd2c1e661e028dc9885cb7399379b8278509`, dirty `true`, SHA-256 `0be3404330b561194ebc07ab09cfb0d759d72c705602b8e566c36c6838d53df8`, built `2026-10-19T13:40:47Z`.
- `dist/v0.3.1-clean-candidate`: commit `f7d8ab10408086926c11689cd82b2f799f2a534c`, dirty `false`, SHA-256 `5029bc2101cdc1fb917f16dec8e4eec59d65fbd45c02aceb3786e99ce1ed86c1`, built `2026-10-19T13:56:10Z`.

Local branch cleanup: `fix/pre-0.4-stabilization` (`f7d8ab10408086926c11689cd82b2f799f2a534c`) and `chore/sync-v0.3.1-distribution` (`341b6ef`) had trees identical to squash merges `f769b62` and `c07a8b6`. Their pointers were removed locally after saving `/private/tmp/kedvio-audit-merged-branches.bundle`. Remote refs and historical branches were not changed.

## Verification and remaining scope

- Full suite: 460 passed, 2 intentionally ignored. Loopback HTTP fixtures require execution outside the socket-restricted sandbox; no external client configuration was changed by this audit.
- Formatting, warnings-denied Clippy, rustdoc, release Python fixtures, actionlint and secret scan pass. Offline cargo-deny passes advisory/bans/license/source policy with existing duplicate-crate and unused-license warnings; no dependency changes were made.
- Independent review reproduced and closed legacy snapshot migration, numeric rounding and invalid trailing-record issues. Focused regressions preserve both source inputs and on-disk state.
- No manual CHANGELOG.md edits, version bump, tag, dispatch, publication, push or merge occurred during this audit. Changes remain reviewable in the working tree on `fix/repository-audit-cleanup`.
- This closes the audit work, not the master plan. Remaining committed implementation and acceptance work must finish before public launch/package distribution can be reconsidered; GitHub Releases continue. Optional AST/general lossless TOON experiments retain their adoption prerequisites and are not release prerequisites.

Policy clarification: the user clarified that “release after PLAN.md completion” meant public launch and distribution (Homebrew and other public registries), not GitHub Releases. The earlier blanket GitHub release hold was corrected accordingly.
