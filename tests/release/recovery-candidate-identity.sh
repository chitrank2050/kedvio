#!/usr/bin/env bash
set -euo pipefail

repository_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
verifier="$repository_root/scripts/release/verify-candidate-run.sh"
expected_commit="0123456789abcdef0123456789abcdef01234567"
expected_workflow_id="24680"

dispatch_run='{"workflowName":"Release","workflowDatabaseId":24680,"headSha":"0123456789abcdef0123456789abcdef01234567","event":"workflow_dispatch"}'
push_run='{"workflowName":"Release","workflowDatabaseId":24680,"headSha":"0123456789abcdef0123456789abcdef01234567","event":"push"}'

printf '%s\n' "$dispatch_run" | bash "$verifier" "$expected_commit" "$expected_workflow_id"
printf '%s\n' "$push_run" | bash "$verifier" "$expected_commit" "$expected_workflow_id"

expect_rejected() {
  local description="$1"
  local candidate_run="$2"
  if printf '%s\n' "$candidate_run" | bash "$verifier" "$expected_commit" "$expected_workflow_id" >/dev/null 2>&1; then
    echo "Candidate verifier accepted $description" >&2
    exit 1
  fi
}

expect_rejected "a same-name workflow with another database ID" \
  '{"workflowName":"Release","workflowDatabaseId":13579,"headSha":"0123456789abcdef0123456789abcdef01234567","event":"workflow_dispatch"}'
expect_rejected "a different workflow name" \
  '{"workflowName":"Other Release","workflowDatabaseId":24680,"headSha":"0123456789abcdef0123456789abcdef01234567","event":"workflow_dispatch"}'
expect_rejected "a different source commit" \
  '{"workflowName":"Release","workflowDatabaseId":24680,"headSha":"fedcba9876543210fedcba9876543210fedcba98","event":"workflow_dispatch"}'
expect_rejected "an unsupported event" \
  '{"workflowName":"Release","workflowDatabaseId":24680,"headSha":"0123456789abcdef0123456789abcdef01234567","event":"schedule"}'
expect_rejected "a run without a workflow database ID" \
  '{"workflowName":"Release","headSha":"0123456789abcdef0123456789abcdef01234567","event":"workflow_dispatch"}'

echo "Recovery candidate identity checks passed."
