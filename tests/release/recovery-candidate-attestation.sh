#!/usr/bin/env bash
set -euo pipefail

repository_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
verifier="$repository_root/scripts/release/verify-candidate-attestation.sh"
fixture_dir="$(mktemp -d)"
trap 'rm -rf "$fixture_dir"' EXIT

archive="$fixture_dir/archive.tar.gz"
touch "$archive"
gh_mock="$fixture_dir/gh"
gh_log="$fixture_dir/gh-args"
cat > "$gh_mock" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "$@" > "$GH_LOG"
exit "${GH_EXIT_CODE:-0}"
MOCK
chmod +x "$gh_mock"

export GH_BIN="$gh_mock"
export GH_LOG="$gh_log"
repository="chitrank2050/kedvio"
source_commit="0123456789abcdef0123456789abcdef01234567"

bash "$verifier" success "$archive" "$repository" "$source_commit"
grep -Fx "attestation" "$gh_log"
grep -Fx "verify" "$gh_log"
grep -Fx "$archive" "$gh_log"
grep -Fx "github.com/$repository/.github/workflows/release.yml" "$gh_log"
grep -Fx "$source_commit" "$gh_log"

GH_EXIT_CODE=1
export GH_EXIT_CODE
if bash "$verifier" success "$archive" "$repository" "$source_commit" >/dev/null 2>&1; then
  echo "Candidate verifier ignored a failed GitHub attestation check." >&2
  exit 1
fi
unset GH_EXIT_CODE

: > "$gh_log"
if bash "$verifier" skipped "$archive" "$repository" "$source_commit"; then
  if [[ -s "$gh_log" ]]; then
    echo "Skipped candidate unexpectedly invoked GitHub CLI." >&2
    exit 1
  fi
else
  echo "Candidate without an attestation should remain eligible for recovery." >&2
  exit 1
fi

echo "Recovery candidate attestation checks passed."
