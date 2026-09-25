#!/usr/bin/env bash
set -euo pipefail

expected_commit="${1:?expected source commit is required}"
expected_workflow_id="${2:?expected workflow database ID is required}"
candidate_run="$(cat)"

if [[ ! "$expected_workflow_id" =~ ^[0-9]+$ ]]; then
  echo "Expected release workflow database ID is invalid." >&2
  exit 1
fi

workflow_name="$(jq -er '.workflowName | strings' <<< "$candidate_run")" || {
  echo "Candidate run has no valid workflow name." >&2
  exit 1
}
workflow_id="$(jq -er '.workflowDatabaseId | tostring | select(test("^[0-9]+$"))' <<< "$candidate_run")" || {
  echo "Candidate run has no valid workflow database ID." >&2
  exit 1
}
head_sha="$(jq -er '.headSha | strings | select(length > 0)' <<< "$candidate_run")" || {
  echo "Candidate run has no valid source commit." >&2
  exit 1
}
event="$(jq -er '.event | strings' <<< "$candidate_run")" || {
  echo "Candidate run has no valid triggering event." >&2
  exit 1
}

if [[ "$workflow_name" != "Release" || "$workflow_id" != "$expected_workflow_id" ]]; then
  echo "Candidate run did not come from this Release workflow." >&2
  exit 1
fi
if [[ "$head_sha" != "$expected_commit" ]]; then
  echo "Candidate run source commit does not match the release tag." >&2
  exit 1
fi
if [[ "$event" != "workflow_dispatch" && "$event" != "push" ]]; then
  echo "Candidate run event must be workflow_dispatch or a tag push." >&2
  exit 1
fi
