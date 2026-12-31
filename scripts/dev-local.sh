#!/bin/sh
# Local Cargo development helpers. Each command has one explicit scope.

set -eu

SCRIPT_DIR=$(CDPATH='' cd "$(dirname "$0")" && pwd)
REPO_ROOT=$(CDPATH='' cd "$SCRIPT_DIR/.." && pwd)
MANIFEST="$REPO_ROOT/Cargo.toml"

usage() {
    cat <<'EOF'
Usage: scripts/dev-local.sh <command>

Commands:
  check             Run product quality gates and offline acceptance/release regressions
  install           Build this checkout and replace the Cargo-installed kedvio binary
  uninstall-binary  Remove the Cargo-installed kedvio binary
  clean-build       Remove this checkout's Cargo target/ build artifacts
  reset-managed     Run Kedvio's interactive uninstaller from this checkout
EOF
}

command_name=${1:-}

case "$command_name" in
    check)
        cd "$REPO_ROOT"
        cargo fmt --check
        cargo clippy --all-targets --locked -- -D warnings
        cargo test --locked
        cargo doc --no-deps --locked
        for test_file in tests/release/*.py; do
            python3 "$test_file"
        done
        for suite in context-comparison cli-gap-acceptance mcp-acceptance mcp-client-acceptance; do
            python3 -m unittest discover -s "tools/$suite" -p 'test_*.py'
        done
        ;;
    install)
        cargo install --path "$REPO_ROOT" --force
        ;;
    uninstall-binary)
        cargo uninstall kedvio
        ;;
    clean-build)
        cargo clean --manifest-path "$MANIFEST"
        ;;
    reset-managed)
        cargo run --manifest-path "$MANIFEST" -- uninstall
        ;;
    -h|--help|help)
        usage
        ;;
    *)
        usage >&2
        exit 2
        ;;
esac
