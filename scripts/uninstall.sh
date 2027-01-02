#!/bin/sh
# =============================================================
# Kedvio Uninstaller: Standalone clean uninstaller
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/uninstall.sh | sh
# =============================================================

set -e

KEDVIO_BIN="${KEDVIO_INSTALL_DIR:-$HOME/.local/bin}/kedvio"

echo "Uninstalling Kedvio..."

if [ -x "$KEDVIO_BIN" ]; then
    kedvio_command="$KEDVIO_BIN"
elif ! kedvio_command=$(command -v kedvio); then
    echo "Kedvio wasn't found in $KEDVIO_BIN or on your PATH, so nothing was removed." >&2
    echo "If you deleted the program by hand, install it again and rerun this script to clean up your clients." >&2
    exit 1
fi

# Only Kedvio can undo its own changes to client settings. If that fails, the command has to
# stay: without it, those settings would point at a program that is gone.
# It gets no input, because under `curl | sh` that would be the rest of this script.
echo "Reverting client configurations and removing managed tools..."
if ! "$kedvio_command" uninstall --purge --yes </dev/null; then
    echo "Clean-up didn't finish, so Kedvio is still installed." >&2
    echo "Fix the problem above, then run: kedvio uninstall --purge" >&2
    exit 1
fi

# A file there that isn't a program isn't Kedvio's.
if [ "$kedvio_command" = "$KEDVIO_BIN" ]; then rm -f "$KEDVIO_BIN"; fi
if [ -e "$kedvio_command" ]; then
    echo "Kedvio cleaned up, but its program couldn't be deleted. Remove it yourself: $kedvio_command" >&2
    exit 1
fi

echo "✓ Kedvio has been uninstalled."
