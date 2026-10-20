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

prs="$(gh pr list --base "$base_branch" --state open --json headRefName,url --limit 1000)"
conflicts="$(jq -r --arg branch "$branch" '.[] | select(.headRefName | startswith("chore/release-v")) | select(.headRefName != $branch) | .url' <<< "$prs")"
[ -z "$conflicts" ] || fail "Another release preparation PR is open: $conflicts"
existing="$(gh pr list --head "$branch" --base "$base_branch" --state all --json url,state --limit 100)"
[ "$(jq 'length' <<< "$existing")" -le 1 ] || fail "Ambiguous preparation PR history for $branch"
if [ "$(jq 'length' <<< "$existing")" = 1 ]; then
  [ "$(jq -r '.[0].state' <<< "$existing")" = OPEN ] || fail "Preparation PR is closed or merged; choose a new version"
fi

if git ls-remote --exit-code --heads origin "$branch" >/dev/null; then
  git fetch origin "refs/heads/$branch"
  git switch --create "$branch" FETCH_HEAD
  git merge-base --is-ancestor "$base_commit" HEAD || fail "Preparation branch is stale; refresh it explicitly before retrying"
  [ "$(git log -1 --format=%s)" = "chore(release): prepare $tag" ] || fail "Preparation branch has custom commits; preserving it"
  while IFS= read -r path; do
    case "$path" in
      Cargo.toml|Cargo.lock|tools/pack-evaluation/Cargo.lock) ;;
      *) fail "Preparation branch contains custom changes; preserving $path" ;;
    esac
  done < <(git diff --name-only "$base_commit" HEAD)
  python3 "$script_dir/set-version.py" "$tag" --root "$PWD" --check-base "$base_commit"
  python3 "$script_dir/verify-version.py" "$tag" --root "$PWD"
else
  code=$?
  [ "$code" = 2 ] || fail "Cannot inspect remote preparation branch"
  [ "$(jq 'length' <<< "$existing")" = 0 ] || fail "Preparation PR branch is missing; restore it explicitly"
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
  # A normal push rejects a concurrently created branch rather than overwriting it.
  git -c core.hooksPath=/dev/null push origin "HEAD:refs/heads/$branch"
fi

if [ "$(jq 'length' <<< "$existing")" = 1 ]; then
  echo "Reusing preparation PR: $(jq -r '.[0].url' <<< "$existing")"
  exit 0
fi
body="$(mktemp)"
trap 'rm -f "$body"' EXIT
{
  echo "<!-- kedvio-release-preparation:$tag -->"
  echo "Prepare $tag by aligning the manifest and both lockfiles without changing dependencies."
  echo
  echo "Review and merge this PR before running Release with mode=create and version=$version."
  echo "Confirm required checks pass before merging. Preparation does not publish or enable public distribution."
  echo
  echo "## Generated release notes preview"
  cat "$notes_preview"
} > "$body"
gh pr create --base "$base_branch" --head "$branch" --title "chore(release): prepare $tag" --body-file "$body"
