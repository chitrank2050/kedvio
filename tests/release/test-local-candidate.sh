#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
builder="$repo_root/scripts/release/build-candidate.sh"

test_dir="$(mktemp -d)"
trap 'rm -rf "$test_dir"' EXIT

echo "Testing local release candidate builder in temporary directory..."
bash "$builder" "$test_dir"

archive_file="$(find "$test_dir" -name "*.tar.gz" | head -n 1)"
if [[ -z "$archive_file" || ! -f "$archive_file" ]]; then
  echo "Error: expected .tar.gz archive not produced" >&2
  exit 1
fi

checksum_file="${archive_file}.sha256"
if [[ ! -f "$checksum_file" ]]; then
  echo "Error: expected .sha256 checksum file not produced" >&2
  exit 1
fi

metadata_file="$test_dir/release-metadata.json"
if [[ ! -f "$metadata_file" ]]; then
  echo "Error: expected release-metadata.json not produced" >&2
  exit 1
fi

# Verify sha256 checksum match
expected_hash="$(cat "$checksum_file" | awk '{print $1}')"
if command -v shasum >/dev/null 2>&1; then
  actual_hash="$(shasum -a 256 "$archive_file" | awk '{print $1}')"
else
  actual_hash="$(sha256sum "$archive_file" | awk '{print $1}')"
fi

if [[ "$expected_hash" != "$actual_hash" ]]; then
  echo "Error: checksum mismatch! Expected $expected_hash, got $actual_hash" >&2
  exit 1
fi

# Verify metadata contains required fields
version="$(jq -er '.version' "$metadata_file")"
commit="$(jq -er '.commit' "$metadata_file")"
target="$(jq -er '.target' "$metadata_file")"
archive="$(jq -er '.archive' "$metadata_file")"
meta_sha="$(jq -er '.sha256' "$metadata_file")"
jq -e '.source_dirty | type == "boolean"' "$metadata_file" >/dev/null

if [[ -z "$version" || -z "$commit" || -z "$target" || -z "$archive" || -z "$meta_sha" ]]; then
  echo "Error: release-metadata.json missing required fields" >&2
  exit 1
fi

if [[ "$meta_sha" != "$actual_hash" ]]; then
  echo "Error: metadata sha256 does not match archive hash" >&2
  exit 1
fi

# Verify extraction and executable in isolation
extract_dir="$test_dir/extracted"
mkdir -p "$extract_dir"
tar -xzf "$archive_file" -C "$extract_dir"

extracted_bin="$(find "$extract_dir" -name "kedvio" -type f | head -n 1)"
if [[ -z "$extracted_bin" || ! -x "$extracted_bin" ]]; then
  echo "Error: extracted kedvio binary is missing or not executable" >&2
  exit 1
fi

version_output="$("$extracted_bin" --version)"
if [[ "$version_output" != *"$version"* ]]; then
  echo "Error: binary reported unexpected version: $version_output" >&2
  exit 1
fi

echo "Local candidate builder test passed successfully."
