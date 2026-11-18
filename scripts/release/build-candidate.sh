#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
out_dir="${1:-$repo_root/dist}"

cd "$repo_root"

mkdir -p "$out_dir"

version="$(cargo metadata --format-version 1 --no-deps | jq -r '.packages[0].version')"
python3 scripts/release/verify-version.py "v$version"
commit_sha="$(git rev-parse HEAD)"
source_dirty=false
if [ -n "$(git status --porcelain)" ]; then
  source_dirty=true
fi
target_triple="$(rustc -vV | awk '/^host:/ {print $2}')"
archive_name="kedvio-v${version}-${target_triple}"
archive_file="${archive_name}.tar.gz"
archive_path="${out_dir}/${archive_file}"

echo "Building release candidate for ${archive_name}..."
cargo build --release --locked

staging_dir="$(mktemp -d)"
trap 'rm -rf "$staging_dir"' EXIT

package_dir="${staging_dir}/${archive_name}"
mkdir -p "$package_dir"

cp "target/release/kedvio" "${package_dir}/kedvio"
if [[ -f "README.md" ]]; then
  cp "README.md" "${package_dir}/"
fi
if [[ -f "LICENSE" ]]; then
  cp "LICENSE" "${package_dir}/"
fi

if command -v strip >/dev/null 2>&1; then
  strip "${package_dir}/kedvio" 2>/dev/null || true
fi

COPYFILE_DISABLE=1 tar -czf "$archive_path" -C "$staging_dir" "$archive_name"

if command -v shasum >/dev/null 2>&1; then
  sha256_hash="$(shasum -a 256 "$archive_path" | awk '{print $1}')"
elif command -v sha256sum >/dev/null 2>&1; then
  sha256_hash="$(sha256sum "$archive_path" | awk '{print $1}')"
else
  echo "Error: neither shasum nor sha256sum found" >&2
  exit 1
fi

printf "%s  %s\n" "$sha256_hash" "$archive_file" > "${archive_path}.sha256"

build_timestamp="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"
metadata_file="${out_dir}/release-metadata.json"

cat <<EOF > "$metadata_file"
{
  "version": "$version",
  "commit": "$commit_sha",
  "source_dirty": $source_dirty,
  "target": "$target_triple",
  "archive": "$archive_file",
  "sha256": "$sha256_hash",
  "timestamp": "$build_timestamp"
}
EOF

echo "Verifying packaged candidate binary in isolated sandbox..."
sandbox_dir="$(mktemp -d)"
trap 'rm -rf "$staging_dir" "$sandbox_dir"' EXIT

tar -xzf "$archive_path" -C "$sandbox_dir"
candidate_bin="${sandbox_dir}/${archive_name}/kedvio"

if [[ ! -x "$candidate_bin" ]]; then
  echo "Error: candidate binary is not executable: $candidate_bin" >&2
  exit 1
fi

python3 scripts/release/verify-version.py "v$version" --binary "$candidate_bin"

HOME="$sandbox_dir/home" mkdir -p "$sandbox_dir/home"
HOME="$sandbox_dir/home" "$candidate_bin" status >/dev/null

echo "Release candidate built and verified successfully:"
echo "  Archive:  $archive_path"
echo "  Checksum: ${archive_path}.sha256"
echo "  Metadata: $metadata_file"
