#!/usr/bin/env bash
# Prepare reviewable version changes; never tag, publish, merge, or force-push.
set -euo pipefail

# Git writes use the repository token; the PR-only App token stays scoped to gh.
git() { GH_TOKEN="${RELEASE_GIT_TOKEN:-${GH_TOKEN:-}}" command git "$@"; }

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
input_version="${1:?Usage: prepare-pr.sh VERSION NOTES_PREVIEW}"
notes_preview="${2:?Usage: prepare-pr.sh VERSION NOTES_PREVIEW}"
base_branch="${RELEASE_BASE_BRANCH:-main}"
python3 "$script_dir/set-version.py" "$input_version" --root "$PWD" --validate
version="${input_version#v}"
tag="v$version"
branch="chore/release-$tag"

fail() { echo "::error::$*" >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || fail "Release preparation requires a clean checkout"
[ -s "$notes_preview" ] || fail "Release notes preview is missing or empty"
git fetch origin "$base_branch" --tags
base_commit="$(git rev-parse "refs/remotes/origin/$base_branch")"
[ "$(git rev-parse HEAD)" = "$base_commit" ] || fail "Run preparation from the current default branch"
if git show-ref --verify --quiet "refs/tags/$tag"; then
  fail "Tag $tag already exists; use Release recovery instead of preparation"
fi

if git ls-remote --exit-code --heads origin "$branch" >/dev/null; then
  fail "Preparation branch $branch already exists; review or resolve it before preparing again"
else
  code=$?
  [ "$code" = 2 ] || fail "Cannot inspect remote preparation branch"
fi
existing="$(gh pr list --head "$branch" --state all --json url --limit 100)"
[ "$(jq 'length' <<< "$existing")" = 0 ] || fail "A preparation PR for $tag already exists; review or resolve it before preparing again"

git switch --create "$branch" "$base_commit"
python3 "$script_dir/set-version.py" "$version" --root "$PWD"
python3 "$script_dir/verify-version.py" "$tag" --root "$PWD"
if git diff --quiet; then
  echo "Versions already aligned to $tag; no release preparation PR is needed."
  exit 0
fi
git config user.name "github-actions[bot]"
git config user.email "41898282+github-actions[bot]@users.noreply.github.com"
git add -- Cargo.toml Cargo.lock tools/pack-evaluation/Cargo.lock
git -c core.hooksPath=/dev/null commit -m "chore(release): prepare $tag"
git -c core.hooksPath=/dev/null push origin "HEAD:refs/heads/$branch"

body="$(mktemp)"
trap 'rm -f "$body"' EXIT
{
  echo "Prepare $tag by aligning the manifest and both lockfiles without changing dependencies."
  echo
  echo "Review and merge this PR before running Release with mode=create and version=$version."
  echo "Confirm required checks pass before merging. Preparation does not publish or enable public distribution."
  echo
  echo "## Generated release notes preview"
  cat "$notes_preview"
} > "$body"
# The PR-only App token cannot read repository contents for gh pr create discovery.
gh api --method POST 'repos/{owner}/{repo}/pulls' \
  -f "base=$base_branch" -f "head=$branch" -f "title=chore(release): prepare $tag" \
  -F "body=@$body" --jq .html_url
