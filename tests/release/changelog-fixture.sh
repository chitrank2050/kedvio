#!/usr/bin/env bash
set -euo pipefail

git_cliff_bin="${1:-git-cliff}"
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
fixture_dir="$(mktemp -d)"
trap 'rm -rf "$fixture_dir"' EXIT

git -C "$fixture_dir" init -q
git -C "$fixture_dir" config user.name "Fixture Author"
git -C "$fixture_dir" config user.email "fixture@example.invalid"
git -C "$fixture_dir" config commit.gpgsign false

add_commit() {
  message="$1"
  printf '%s\n' "$message" >> "$fixture_dir/history.txt"
  git -C "$fixture_dir" add history.txt
  git -C "$fixture_dir" commit -q -m "$message"
}

add_commit 'feat(report): add savings view (fixes #12)'
add_commit 'fix(hooks)!: preserve client output (#34)'
add_commit 'test(release): verify changelog ordering'

(
  cd "$fixture_dir"
  "$git_cliff_bin" --config "$repo_root/cliff.toml" --unreleased \
    --tag v9.9.9 --offline --strip header --output "$fixture_dir/notes.md"
)

notes="$fixture_dir/notes.md"
grep -Fq '[Full Changelog](https://github.com/chitrank2050/kedvio/commits/v9.9.9)' "$notes"
grep -Fq '**report:**' "$notes"
grep -Fq '[**breaking**]' "$notes"
grep -Fq 'https://github.com/chitrank2050/kedvio/issues/12' "$notes"
grep -Fq 'https://github.com/chitrank2050/kedvio/pull/34' "$notes"

features_line="$(grep -n '^### Features$' "$notes" | cut -d: -f1)"
bugs_line="$(grep -n '^### Bug Fixes$' "$notes" | cut -d: -f1)"
testing_line="$(grep -n '^### Testing$' "$notes" | cut -d: -f1)"
test -n "$features_line" && test -n "$bugs_line" && test -n "$testing_line"
test "$features_line" -lt "$bugs_line"
test "$bugs_line" -lt "$testing_line"

duplicate_commits="$(grep -Eo '/commit/[0-9a-f]+' "$notes" | sort | uniq -d)"
test -z "$duplicate_commits"
commit_count="$(grep -Eo '/commit/[0-9a-f]+' "$notes" | wc -l | tr -d ' ')"
test "$commit_count" -eq 3

grep -Fq '<summary>Internal changes</summary>' "$notes"

# A release with no internal changes has no empty box for them.
git -C "$fixture_dir" tag v9.9.9
add_commit 'fix: one change people notice'
(
  cd "$fixture_dir"
  "$git_cliff_bin" --config "$repo_root/cliff.toml" --unreleased \
    --tag v9.9.10 --offline --strip header --output "$fixture_dir/public.md"
)
grep -Fq 'One change people notice' "$fixture_dir/public.md"
if grep -Fq 'details>' "$fixture_dir/public.md"; then
  echo "Release notes carry an empty Internal changes box." >&2
  exit 1
fi

echo "Changelog fixture passed: categories, order, scope, breaking marker, issue/PR/commit links, and uniqueness."
