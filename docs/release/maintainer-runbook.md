# Kedvio Maintainer Runbook: Releases

> Homebrew, crates.io and other registries are off. To turn them on, set `public_distribution` in `.release-policy.toml` and check it with `python3 scripts/release/verify-release-policy.py --channel public`. GitHub Releases use `--channel github`.

How to publish a Kedvio release, and what to do when one fails.

## 1. Publish a release

1. In **Actions › Prepare Release**, choose **Run workflow** and enter a version such as `0.5.11`. It opens a pull request that changes only the version in `Cargo.toml` and `Cargo.lock`, with a preview of the release notes.
2. To add highlights above the generated list, commit `docs/release/notes/v<version>.md` to that pull request.
3. Merge it when its checks pass. **Merging publishes the release.**

The rest happens on GitHub:

| Step    | Workflow          | What it does                                                                                            |
| ------- | ----------------- | ------------------------------------------------------------------------------------------------------- |
| Tag     | `tag-release.yml` | Tags the merged commit and starts the release                                                           |
| Check   | `release.yml`     | Checks that the version is new, on `main` and the same everywhere, and writes the notes                 |
| Tests   | `release.yml`     | Waits for CI on that commit, so the same tests don't run twice                                          |
| Build   | `release.yml`     | Builds the Apple Silicon program from scratch, without a cache and without permission to publish        |
| Publish | `release.yml`     | Checks the files, records where they were built and publishes them. It runs no code from the repository |

Only a pull request from this repository, on a branch named `chore/release-v<version>`, is tagged. A version tag pushed by hand starts the same release.

To check where a download was built, run `gh attestation verify kedvio-aarch64-apple-darwin.tar.gz --repo chitrank2050/kedvio`.

Preparation refuses a version that is older, already tagged or already has a branch or pull request, and never force-pushes. If it pushed the branch but couldn't open the pull request, open it by hand. It uses the Chitrank GitHub App (`CHITRANK_BOT_CLIENT_ID` and `CHITRANK_BOT_PRIVATE_KEY`), because GitHub doesn't run checks on pull requests opened with its own token. The App can only write pull requests.

After a change to `Cargo.lock`, run `python3 scripts/release/licenses.py`. It writes the texts that `kedvio licenses` prints. CI and the release stop when its list of libraries doesn't match `Cargo.lock`. A release archive must hold only the program, because installed versions refuse anything else.

There is no Homebrew formula in the repository until public distribution is authorized; the last one, for 0.3.1, is in the Git history. When adding one, take the URL and SHA-256 together from the exact published asset, audit it in a local tap and test installation. Do not put an unpublished URL or a locally built candidate's digest into it.

To regenerate the README demo, install VHS and run `cargo build --release --locked`, followed by `PATH="$PWD/target/release:$PATH" vhs docs/demo.tape` from the repository root. The recording only reads a source file in this repository and changes no settings. If `src/state/receipt.rs` changes, update the line numbers in `docs/demo.tape` first.

## 2. If a release fails

Open the failed run and choose **Re-run failed jobs**. Files that were already built are kept for 30 days, so what gets published is the build that was checked. An old run can't publish after a newer version is out.

If the release itself is wrong, fix it and publish the next version. A tag can't be moved and a published file can't be replaced.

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
