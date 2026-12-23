# Kedvio Maintainer Runbook: Release, Verification & Recovery

> GitHub Releases, tags and recovery continue through the normal workflow. The hold covers making the project public and public distribution through Homebrew, crates.io and other registries. Complete the committed PLAN.md and obtain explicit user public-launch authorization before enabling `public_distribution` in `.release-policy.toml`; validate with `python3 scripts/release/verify-release-policy.py --channel public`. GitHub Releases use `--channel github` and do not require plan completion. CHANGELOG.md stays pipeline-owned.

This internal document records the procedures for creating, validating, recovering, and rolling back official Kedvio releases.

[PLAN.md](../../PLAN.md) defines the current CLI-only v0.4.0 product and completion requirements. Historical implementation plans and app acceptance are not additional CLI release gates. This runbook describes mechanics; it does not enlarge that scope.

## 1. Release Process (GitHub Actions)

Release preparation and publication are separate so version changes can be reviewed before any tag or asset is created. Use **Prepare Release** (`.github/workflows/prepare-release.yml`) from the default branch with a stable version such as `0.3.2` or `v0.3.2`.

Preparation validates the release policy and current version records, then updates only the Kedvio package version in `Cargo.toml` and `Cargo.lock`. Dependencies remain unchanged; closed research lockfiles are not release inputs. It pushes `chore/release-v<version>` and opens a PR with a generated release-notes preview and any checked-in optional highlights. CHANGELOG.md remains pipeline-owned; preparation does not edit it manually or publish anything.

Preparation accepts stable versions only and rejects downgrades, published tags and inconsistent version records. If the target preparation branch or any PR for that branch already exists, it stops without modifying either. Review and finish the existing PR, or choose a new version if it was closed. A branch without a PR can be reviewed and explicitly removed before rerunning. There is no automated retry, branch refresh or recovery. If a run pushes the branch but fails to open its PR, open that PR manually and regenerate the notes preview. Automation never force-pushes. If the default branch is already aligned, preparation reports that no version PR is needed.

Preparation reuses the existing Chitrank GitHub App (`CHITRANK_BOT_CLIENT_ID` and `CHITRANK_BOT_PRIVATE_KEY`) with pull-request write permission to open PRs. Git operations use the separately scoped repository `GITHUB_TOKEN`; the App does not need content-write permission. This avoids changing the repository-wide setting that blocks Actions from creating/approving PRs. The App must remain installed on this repository. No additional long-lived secret is introduced.

App-created PRs trigger the normal PR workflows; see [GitHub token workflow behavior](https://docs.github.com/en/actions/concepts/security/github_token). Confirm required checks have actually passed before merging; a missing, skipped or approval-pending check is not a pass. Private-repository CI visibility guards still apply; publication reruns the full release checks.

After reviewing and merging the preparation PR:

1. Complete the applicable corrective-release checks in [the v0.3.0 audit](v0.3.0-audit.md). Source builds require Rust 1.89+. Do not move an existing tag or replace its artifacts.
2. Trigger **Release** (`.github/workflows/release.yml`) from the merged default branch, with the same version and `mode=create`. This step publishes immediately after validation; it is not preparation.
3. The publication workflow builds and checks the Apple Silicon binary, creates and verifies its SHA-256 receipt, generates final Conventional Commit notes, archives the candidate for 90 days and publishes the GitHub release.

When GitHub Actions can't run, publish from a Mac instead. On a local branch at the merged `origin/main`, run `scripts/release/local-release.sh build vX.Y.Z`, review `dist/local/`, then run the same script with `publish`. It makes the same checks as the workflow and publishes only the files it built. Local releases have no archived candidate.

Publication rejects mismatches between tag, root manifest, root lockfile and executable before creating a tag or publishing assets. Release helper scripts require Python 3.11+ (standard library only). Optional highlights in `docs/release/notes/<tag>.md` are prepended to the generated commit list before candidate archival. The preparation PR contains a preview; final notes are regenerated from merged history, including subsequent commits. Recovery reuses archived final notes unchanged.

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
