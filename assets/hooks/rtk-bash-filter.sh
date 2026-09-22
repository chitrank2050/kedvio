#!/bin/bash
# BEGIN KEDVIO MANAGED: rtk
# PreToolUse hook for Claude Code to compress command output via RTK (Rust Token Killer).
# Fast path: non-matching commands pass through with <5ms overhead.
# Fail open: if rtk encounters an error or is missing, original command runs untouched.

if [ "$1" = "--exec" ]; then
  shift
fi

CMD="$*"
if [ -z "$CMD" ]; then
  exit 0
fi

# Locate rtk executable
RTK_BIN="${KEDVIO_RTK_BIN:-$HOME/Library/Application Support/Kedvio/tools/rtk/current/rtk}"
if [ ! -x "$RTK_BIN" ]; then
  # Fail open immediately (<1ms) if rtk binary is not found or not executable
  exit 0
fi

# Extract primary binary/command
FIRST_WORD=$(echo "$CMD" | awk '{print $1}')
case "$FIRST_WORD" in
  cargo|npm|npx|pnpm|yarn|pytest|git|make|go|docker|kubectl)
    ;;
  *)
    # Fast path exit for lightweight commands (<5ms)
    exit 0
    ;;
esac

# Execute filter or command wrapper
"$RTK_BIN" run -- "$@" 2>/dev/null || "$@"
exit 0
# END KEDVIO MANAGED: rtk
