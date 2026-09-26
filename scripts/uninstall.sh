#!/bin/sh
# =============================================================
# Kedvio Uninstaller: Standalone clean uninstaller
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/uninstall.sh | sh
# =============================================================

set -e

INSTALL_DIR="${KEDVIO_INSTALL_DIR:-$HOME/.local/bin}"
KEDVIO_BIN="$INSTALL_DIR/kedvio"
KEDVIO_HOME="${KEDVIO_HOME:-$HOME/.kedvio}"

echo "Uninstalling Kedvio..."

# 1. If kedvio binary exists, run kedvio uninstall to cleanly revert client configs and delete state
if [ -x "$KEDVIO_BIN" ]; then
    echo "Reverting client configurations and removing managed tools..."
    "$KEDVIO_BIN" uninstall --purge --yes || true
elif command -v kedvio >/dev/null 2>&1; then
    echo "Reverting client configurations and removing managed tools..."
    kedvio uninstall --purge --yes || true
fi

# 2. Ensure executable is removed from INSTALL_DIR
if [ -f "$KEDVIO_BIN" ]; then
    echo "Removing $KEDVIO_BIN..."
    rm -f "$KEDVIO_BIN"
fi

# 3. Clean up Kedvio root directory if still present
if [ -d "$KEDVIO_HOME" ]; then
    echo "Removing $KEDVIO_HOME..."
    rm -rf "$KEDVIO_HOME"
fi

echo "✓ Kedvio has been completely uninstalled from your system."
