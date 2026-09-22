# Audit remediation implementation plan

**Goal:** Resolve the confirmed implementation audit failures before release acceptance.

**Architecture:** Keep the single-binary, direct-client runtime model. Use atomic file replacement, receipt-based ownership, one exclusive mutation lock, and rollback checkpoints for filesystem changes. Native client plugin operations remain explicitly client-managed and must report failures.

**Spec:** PLAN.md and the implementation audit of commit 320e2bd, approved for remediation by the user.

**Constraints:** macOS Apple Silicon; no daemon, proxy, system runtime dependency, unsafe Rust, or production unwrap/expect. Public APIs have documentation. Existing user content is preserved. No release is published as part of source correction.

## Runtime and downloads

- [x] Add regressions for executable archive modes, valid internal symlinks, path escape, and hanging subprocesses.
- [x] Preserve safe permissions; validate resolved paths; kill and reap timed-out processes.
- [x] Verify the Codebase Memory pinned upstream artifact location and hash using official release metadata.

## Client adapters and hooks

- [x] Reproduce managed-update and user-customization cases across adapters.
- [x] Correct ownership comparisons and use durable atomic writes for configs and receipts.
- [x] Register executable Claude handlers; consume stdin events and return supported responses.
- [x] Exercise hook execution, idempotence, and customized-entry preservation.

## Lifecycle

- [x] Add tests for update inventory, active-version decisions, failed uninstall, and exclusive mutation.
- [x] Connect mutating command entry points to the shared exclusive lock.
- [x] Preserve active installations on failed Context7 activation and config writes.
- [x] Propagate cleanup failures without destroying ownership evidence.
- [ ] Add a durable multi-file crash-recovery journal for every lifecycle operation.

## Release evidence

- [x] Treat catalog assets as executable inputs in CI.
- [x] Replace the invalid Codebase Memory metadata with verified release values.
- [x] Record package-manager integrity policy accurately; remove unsupported completion claims.
- [x] Document a reproducible isolated macOS live acceptance procedure.
- [ ] Run and record the isolated macOS live acceptance procedure.

## Verification

- [x] Run targeted regressions after each change.
- [x] Independently review the combined patch.
- [x] Pass cargo fmt --check, cargo clippy --all-targets, cargo test, cargo doc --no-deps with zero warnings.
