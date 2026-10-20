# Kedvio Maintainer Runbook: Release, Verification & Recovery

> GitHub Releases, tags and recovery continue through the normal workflow. The hold covers making the project public and public distribution through Homebrew, crates.io and other registries. Complete the committed PLAN.md and obtain explicit user public-launch authorization before enabling `public_distribution` in `.release-policy.toml`; validate with `python3 scripts/release/verify-release-policy.py --channel public`. GitHub Releases use `--channel github` and do not require plan completion. CHANGELOG.md stays pipeline-owned.


This internal document records the procedures for creating, validating, recovering, and rolling back official Kedvio releases.

## 1. Release Process (GitHub Actions)

Official releases are automated via `.github/workflows/release.yml`.

To publish a release:
0. Complete the corrective-release checklist in [the v0.3.0 audit](v0.3.0-audit.md). Align Cargo.toml and Cargo.lock to the chosen version; source builds require Rust 1.88+. Run the release fixture tests and all quality gates before committing. Do not move an existing release tag or replace its artifacts.
1. Trigger the **Release** workflow with a semantic version (e.g. `0.1.0`).
2. The workflow performs:
   - macOS Apple Silicon candidate compilation and packaging.
   - SHA-256 digest creation and verification.
   - Categorized release notes generation from Conventional Commits using `git-cliff`.
   - Notes review and changelog fixture validation.
   - Release candidate archiving (90-day retention).
   - Publication of the official GitHub release with tarball and `.sha256` checksum file.

The workflow rejects mismatches between tag, manifest, lockfile and executable versions before creating a tag or publishing assets. Release helper scripts require Python 3.11+ (standard library only). Optional highlights in `docs/release/notes/<tag>.md` are prepended to the generated commit list before candidate archival. Recovery reuses those archived notes unchanged.

New checksum receipts use the archive basename, so `shasum -a 256 --check <archive>.sha256` works beside the downloaded archive. Recovery also accepts historical receipts naming `dist/<archive>` without modifying their bytes.

The checked-in Homebrew formula targets the verified 0.3.1 artifact. For later releases, update its URL and SHA-256 together from the exact published asset, audit it in a local tap and test installation. Do not put an unpublished URL or a locally built candidate's digest into the distribution formula. Private GitHub assets require authenticated download; an anonymous Homebrew fetch returns 404. During private-repository testing, use `gh release download`, verify the receipt, and place those exact bytes at the formula cache path returned by `brew --cache --formula <tap>/kedvio` before installing.

To regenerate the README demo, install VHS and run `cargo build --release --locked`, followed by `PATH="$PWD/target/release:$PATH" vhs docs/demo.tape` from the repository root. The recording uses the committed sample workspace and changes no client settings.

## 2. Release Recovery Workflow

If release publication fails after tagging or during upload:
1. Locate the candidate workflow run ID from the failed workflow summary.
2. Re-run the Release workflow with:
   - Target version: same version tag (e.g. `0.1.0`).
   - Action: `recover`.
   - Candidate run ID: the numeric workflow run ID.
3. The recovery pipeline:
   - Downloads the archived candidate artifact from the original run.
   - Verifies that git tag, source commit SHA, archive digest, and checksum match.
   - Verifies provenance attestation if present against the repository and workflow identity.
   - Publishes without recompiling to guarantee byte-for-byte artifact immutability.

For detailed live-acceptance steps and macOS runner testing, see [live-acceptance.md](live-acceptance.md).
