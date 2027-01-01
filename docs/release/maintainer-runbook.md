# Kedvio Maintainer Runbook: Release, Verification & Recovery

> Homebrew, crates.io and other registries are off. To turn them on, set `public_distribution` in `.release-policy.toml` and check it with `python3 scripts/release/verify-release-policy.py --channel public`. GitHub Releases use `--channel github`.

How to create, check, recover and roll back official Kedvio releases.

## 1. Release Process (GitHub Actions)

Release preparation and publication are separate so version changes can be reviewed before any tag or asset is created. Use **Prepare Release** (`.github/workflows/prepare-release.yml`) from the default branch with a stable version such as `0.3.2` or `v0.3.2`.

Preparation validates the release policy and current version records, then updates only the Kedvio package version in `Cargo.toml` and `Cargo.lock`. Dependencies remain unchanged. It pushes `chore/release-v<version>` and opens a PR with a generated release-notes preview and any checked-in optional highlights. CHANGELOG.md remains pipeline-owned; preparation does not edit it manually or publish anything.

Preparation accepts stable versions only and rejects downgrades, published tags and inconsistent version records. If the target preparation branch or any PR for that branch already exists, it stops without modifying either. Review and finish the existing PR, or choose a new version if it was closed. A branch without a PR can be reviewed and explicitly removed before rerunning. There is no automated retry, branch refresh or recovery. If a run pushes the branch but fails to open its PR, open that PR manually and regenerate the notes preview. Automation never force-pushes. If the default branch is already aligned, preparation reports that no version PR is needed.

Preparation reuses the existing Chitrank GitHub App (`CHITRANK_BOT_CLIENT_ID` and `CHITRANK_BOT_PRIVATE_KEY`) with pull-request write permission to open PRs. Git operations use the separately scoped repository `GITHUB_TOKEN`; the App does not need content-write permission. This avoids changing the repository-wide setting that blocks Actions from creating/approving PRs. The App must remain installed on this repository. No additional long-lived secret is introduced.

App-created PRs trigger the normal PR workflows; see [GitHub token workflow behavior](https://docs.github.com/en/actions/concepts/security/github_token). Confirm required checks have actually passed before merging; a missing, skipped or approval-pending check is not a pass. Private-repository CI visibility guards still apply; publication reruns the full release checks.

After reviewing and merging the preparation PR:

1. Confirm the required checks passed on the merged commit. Source builds require Rust 1.89+. Do not move an existing tag or replace its artifacts.
2. Trigger **Release** (`.github/workflows/release.yml`) from the merged default branch, with the same version and `mode=create`. This step publishes immediately after validation; it is not preparation.
3. The publication workflow builds and checks the Apple Silicon binary, creates and verifies its SHA-256 receipt, generates final Conventional Commit notes, archives the candidate for 90 days and publishes the GitHub release.

When GitHub Actions can't run, publish from a Mac instead. On a local branch at the merged `origin/main`, run `scripts/release/local-release.sh build vX.Y.Z`, review `dist/local/`, then run the same script with `publish`. It makes the same checks as the workflow and publishes only the files it built. Local releases have no archived candidate.

Publication rejects mismatches between tag, root manifest, root lockfile and executable before creating a tag or publishing assets. Release helper scripts require Python 3.11+ (standard library only). Optional highlights in `docs/release/notes/<tag>.md` are prepended to the generated commit list before candidate archival. The preparation PR contains a preview; final notes are regenerated from merged history, including subsequent commits. Recovery reuses archived final notes unchanged.

New checksum receipts use the archive basename, so `shasum -a 256 --check <archive>.sha256` works beside the downloaded archive. Recovery also accepts historical receipts naming `dist/<archive>` without modifying their bytes.

After a change to `Cargo.lock`, run `python3 scripts/release/licenses.py`. It writes the texts that `kedvio licenses` prints. CI and both release paths stop when its list of libraries doesn't match `Cargo.lock`. A release archive must hold only the program, because installed versions refuse anything else.

There is no Homebrew formula in the repository until public distribution is authorized; the last one, for 0.3.1, is in the Git history. When adding one, take the URL and SHA-256 together from the exact published asset, audit it in a local tap and test installation. Do not put an unpublished URL or a locally built candidate's digest into it.

To regenerate the README demo, install VHS and run `cargo build --release --locked`, followed by `PATH="$PWD/target/release:$PATH" vhs docs/demo.tape` from the repository root. The recording only reads a source file in this repository and changes no settings. If `src/state/receipt.rs` changes, update the line numbers in `docs/demo.tape` first.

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

If the candidate itself is wrong, fix it and release the next version. The tag can't be moved.

## 3. Repository Rules

- **`main`:** changes only through a pull request, with its checks passed and its conversations resolved. An admin can skip this when merging a pull request, but can't push to `main`.
- **Version tags:** nobody can move or delete a `v*` tag.
- **Releases:** the files of a published release can't be changed. A version number can't be used again, even if the release or the repository is deleted.

```sh
gh api repos/chitrank2050/kedvio/rulesets --input .github/rulesets/main.json
gh api repos/chitrank2050/kedvio/rulesets --input .github/rulesets/tags.json
gh api --method PUT repos/chitrank2050/kedvio/immutable-releases
```

GitHub allows rules on a free account only when the repository is public. It doesn't read the files by itself: after changing one, change the rule in **Settings › Rules** too. If a job's name in the workflows changes, change it in `main.json` and in the rule as well, or no pull request can be merged.

Don't require **Types and build**. It runs only when the website changes, so every other pull request would wait for it forever.

For detailed live-acceptance steps and macOS runner testing, see [live-acceptance.md](live-acceptance.md).
