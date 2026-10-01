# Kedvio Maintainer Runbook: Release, Verification & Recovery

This internal document records the procedures for creating, validating, recovering, and rolling back official Kedvio releases.

## 1. Release Process (GitHub Actions)

Official releases are automated via `.github/workflows/release.yml`.

To publish a release:
1. Trigger the **Release** workflow with a semantic version (e.g. `0.1.0`).
2. The workflow performs:
   - macOS Apple Silicon candidate compilation and packaging.
   - SHA-256 digest creation and verification.
   - Categorized release notes generation from Conventional Commits using `git-cliff`.
   - Notes review and changelog fixture validation.
   - Release candidate archiving (90-day retention).
   - Publication of the official GitHub release with tarball and `.sha256` checksum file.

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

For detailed live-acceptance steps and macOS runner testing, see [live-acceptance.md](file:///Users/chitrank/dev/github-chitrank2050/kedvio/docs/release/live-acceptance.md).
