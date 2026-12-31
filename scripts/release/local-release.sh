#!/usr/bin/env bash
# Builds and publishes a release from this Mac, for when GitHub Actions can't run.
# It follows .github/workflows/release.yml.
#
#   local-release.sh build v0.4.19     check main, build it and write dist/local/
#   local-release.sh publish v0.4.19   tag that commit and publish exactly those files
#
# Run it on a named local branch at origin/main, because the push hook checks the branch name.
# Needs git-cliff, gh and Python 3.11 or newer; set PYTHON when python3 is older.
set -euo pipefail

mode="${1:-}"
tag="${2:-}"
if [[ ! "$mode" =~ ^(build|publish)$ || ! "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "Usage: $0 build|publish vX.Y.Z" >&2
  exit 2
fi
fail() {
  echo "Error: $1" >&2
  exit 1
}

# A tag left from an earlier try must not reach GitHub, where it would start a release.
points_here() {
  [ "$(git rev-parse "$tag^{commit}")" = "$commit" ] || fail "$tag points to another commit"
}

cd "$(dirname "${BASH_SOURCE[0]}")/../.."
python="${PYTHON:-python3}"
out="$PWD/dist/local"
name="kedvio-aarch64-apple-darwin.tar.gz"
target="${CARGO_TARGET_DIR:-$PWD/target}"
binary="$target/aarch64-apple-darwin/release/kedvio"

git fetch --quiet --tags origin
[ -z "$(git status --porcelain)" ] || fail "the checkout has uncommitted changes"
commit="$(git rev-parse HEAD)"
[ "$commit" = "$(git rev-parse origin/main)" ] || fail "HEAD is not origin/main; merge first, then check it out"

if [ "$mode" = build ]; then
  [ -z "$(git ls-remote origin "refs/tags/$tag")" ] || fail "$tag already exists"
  "$python" scripts/release/verify-release-policy.py --channel github
  "$python" tests/release/version-guard.py
  "$python" scripts/release/verify-version.py "$tag"
  "$python" scripts/release/licenses.py --check
  cargo fmt --all -- --check
  cargo clippy --all-targets --locked -- -D warnings
  cargo test --all-features --locked
  cargo doc --no-deps --locked
  "$python" -m unittest discover -s tools/mcp-acceptance -p 'test_*.py'

  # Personal paths would otherwise end up inside the published binary.
  MACOSX_DEPLOYMENT_TARGET=11.0 \
    RUSTFLAGS="--remap-path-prefix=$HOME=/home --remap-path-prefix=$PWD=/src --remap-path-prefix=$target=/target" \
    CFLAGS="-ffile-prefix-map=$HOME=/home -ffile-prefix-map=$PWD=/src -ffile-prefix-map=$target=/target" \
    cargo build --release --locked --target aarch64-apple-darwin
  "$python" scripts/release/verify-version.py "$tag" --binary "$binary"
  if grep -aqF -e "$HOME" -e "$PWD" "$binary"; then
    fail "the binary contains a path from this Mac"
  fi

  rm -rf "$out"
  mkdir -p "$out"
  COPYFILE_DISABLE=1 tar --uname runner --gname staff -czf "$out/$name" -C "$(dirname "$binary")" kedvio
  (cd "$out" && shasum -a 256 "$name" > "$name.sha256")
  git cliff --config cliff.toml --unreleased --tag "$tag" --offline --strip header --output "$out/notes.md"
  grep -q '^\[Full Changelog\]' "$out/notes.md" || fail "the commit list is incomplete"
  "$python" tests/release/notes-composition.py
  "$python" scripts/release/compose-notes.py "$tag" "$out/notes.md" "$out/notes.md"
  digest="$(shasum -a 256 "$out/$name")"
  printf 'tag=%s\ncommit=%s\nsha256=%s\n' "$tag" "$commit" "${digest%% *}" > "$out/candidate.txt"
  echo "Built $tag from $commit in $out. Nothing is published."
  exit 0
fi

digest="$(shasum -a 256 "$out/$name")"
[ "$(cat "$out/candidate.txt" 2>/dev/null)" = "$(printf 'tag=%s\ncommit=%s\nsha256=%s' "$tag" "$commit" "${digest%% *}")" ] ||
  fail "build $tag from this commit first"
[ "$(cat "$out/$name.sha256")" = "$(cd "$out" && shasum -a 256 "$name")" ] || fail "the checksum file doesn't match $name"
if ! gh release view "$tag" >/dev/null 2>&1; then
  if [ -z "$(git ls-remote origin "refs/tags/$tag")" ]; then
    git rev-parse -q --verify "refs/tags/$tag" >/dev/null || git tag -a "$tag" "$commit" -m "Release $tag"
    points_here
    git push origin "refs/tags/$tag"
  fi
  points_here
  gh release create "$tag" "$out/$name" "$out/$name.sha256" --verify-tag --title "$tag" --notes-file "$out/notes.md"
fi
check="$(mktemp -d)"
trap 'rm -rf "$check"' EXIT
gh release download "$tag" --dir "$check"
cmp "$out/$name" "$check/$name"
cmp "$out/$name.sha256" "$check/$name.sha256"
echo "Published $tag. The downloaded files match the ones built here."
