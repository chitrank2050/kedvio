#!/bin/sh
# Development checks use npm's latest stable tags without a project manifest.
set -eu
if [ "$#" -gt 1 ]; then
  echo 'Usage: scripts/format/content.sh [--check|--write]' >&2
  exit 2
fi
mode=${1:---check}
case "$mode" in
  --check|--write) ;;
  *) echo 'Usage: scripts/format/content.sh [--check|--write]' >&2; exit 2 ;;
esac
cd "$(dirname "$0")/../.."
# Downloaded tooling stays in npm's cache; do not run dependency lifecycle hooks.
export npm_config_ignore_scripts=true
npx --yes prettier@latest "$mode" '**/*.md'
if [ "$mode" = '--check' ]; then
  npx --yes markdownlint-cli@latest '**/*.md'
fi
python3 scripts/format/jsonl.py "$mode"
