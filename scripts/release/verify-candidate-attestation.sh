#!/usr/bin/env bash
set -euo pipefail

attestation_status="${1:?candidate attestation status is required}"
archive="${2:?candidate archive path is required}"
repository="${3:?repository owner/name is required}"
source_commit="${4:?source commit is required}"
gh_bin="${GH_BIN:-gh}"

if [[ "$attestation_status" == "skipped" ]]; then
  echo "Candidate has no provenance attestation; verification skipped."
  exit 0
fi

if [[ "$attestation_status" != "success" ]]; then
  echo "Candidate attestation status is invalid." >&2
  exit 1
fi
if [[ ! "$repository" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]]; then
  echo "Repository identity is invalid." >&2
  exit 1
fi
if [[ ! "$source_commit" =~ ^[0-9a-fA-F]{40,64}$ ]]; then
  echo "Source commit digest is invalid." >&2
  exit 1
fi
if [[ ! -f "$archive" ]]; then
  echo "Candidate archive does not exist." >&2
  exit 1
fi

"$gh_bin" attestation verify "$archive" \
  --repo "$repository" \
  --signer-workflow "github.com/$repository/.github/workflows/release.yml" \
  --source-digest "$source_commit"
