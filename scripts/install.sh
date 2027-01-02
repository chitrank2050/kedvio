#!/bin/sh
# =============================================================
# Kedvio Installer: Standalone binary installer
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
# =============================================================

set -e

# Runs only once the whole script has arrived: `curl | sh` could otherwise run half of it.
main() {

REPO="chitrank2050/kedvio"
INSTALL_DIR="${KEDVIO_INSTALL_DIR:-$HOME/.local/bin}"
case "$INSTALL_DIR" in
    /*) ;;
    *) INSTALL_DIR="$PWD/$INSTALL_DIR" ;;
esac

# An older Kedvio gets replaced; anything else with that name stays.
TARGET="$INSTALL_DIR/kedvio"
if [ -d "$TARGET" ] || { [ -e "$TARGET" ] && [ ! -x "$TARGET" ]; }; then
    echo "Error: $TARGET exists and isn't a program. Move it, or set KEDVIO_INSTALL_DIR to another folder." >&2
    exit 1
fi

# 1. Verify platform
OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS:$ARCH" in
    Darwin:arm64|Darwin:aarch64)
        TARGET_TRIPLE=aarch64-apple-darwin
        echo "Detected macOS on Apple Silicon ($ARCH)."
        ;;
    Darwin:*)
        echo "Error: Kedvio currently supports Apple Silicon (aarch64/arm64) only. Detected: $ARCH" >&2
        exit 1
        ;;
    Linux:x86_64|Linux:amd64) TARGET_TRIPLE=x86_64-unknown-linux-gnu ;;
    Linux:aarch64|Linux:arm64) TARGET_TRIPLE=aarch64-unknown-linux-gnu ;;
    *) echo "Error: Unsupported system: $OS $ARCH." >&2; exit 1 ;;
esac

if command -v shasum >/dev/null 2>&1; then
    checksum() { shasum -a 256 "$1"; }
elif command -v sha256sum >/dev/null 2>&1; then
    checksum() { sha256sum "$1"; }
else
    echo "Error: Install sha256sum or shasum first." >&2
    exit 1
fi

# 2. Determine release version
if [ -z "$KEDVIO_VERSION" ]; then
    echo "Fetching latest release version from GitHub..."
    LATEST_URL="https://api.github.com/repos/$REPO/releases/latest"
    KEDVIO_VERSION=$(curl -sSL "$LATEST_URL" | grep '"tag_name":' | sed -E 's/.*"([^"]+)".*/\1/')
    if [ -z "$KEDVIO_VERSION" ]; then
        echo "Error: Failed to determine latest release version from GitHub API." >&2
        exit 1
    fi
fi

echo "Target version: $KEDVIO_VERSION"

# 3. Download tarball and checksum
TARBALL_NAME="kedvio-$TARGET_TRIPLE.tar.gz"
DOWNLOAD_URL="https://github.com/$REPO/releases/download/$KEDVIO_VERSION/$TARBALL_NAME"
CHECKSUM_URL="$DOWNLOAD_URL.sha256"

TMP_DIR="$(mktemp -d)"
cleanup() {
    rm -rf "$TMP_DIR"
}
trap cleanup EXIT INT TERM

echo "Downloading $DOWNLOAD_URL..."
curl -fsSL "$DOWNLOAD_URL" -o "$TMP_DIR/$TARBALL_NAME"

echo "Downloading checksum $CHECKSUM_URL..."
curl -fsSL "$CHECKSUM_URL" -o "$TMP_DIR/$TARBALL_NAME.sha256"

# 4. Verify SHA-256 checksum
echo "Verifying SHA-256 checksum..."
cd "$TMP_DIR"
# Compares the hash itself, because some older checksum files name the archive by another path.
EXPECTED_HASH=$(awk 'NR == 1 {print $1}' "$TARBALL_NAME.sha256")
ACTUAL_HASH=$(checksum "$TARBALL_NAME")
ACTUAL_HASH=${ACTUAL_HASH%% *}
if [ -z "$ACTUAL_HASH" ] || [ "$EXPECTED_HASH" != "$ACTUAL_HASH" ]; then
    echo "Error: Checksum mismatch! Expected $EXPECTED_HASH, got $ACTUAL_HASH" >&2
    exit 1
fi
echo "$TARBALL_NAME: OK"

# 5. Extract binary
echo "Extracting binary..."
tar -xzf "$TARBALL_NAME"

# 6. Install to target directory
mkdir -p "$INSTALL_DIR"
mv kedvio "$INSTALL_DIR/kedvio"
chmod +x "$INSTALL_DIR/kedvio"

echo "Successfully installed Kedvio to $INSTALL_DIR/kedvio"

# 7. Check PATH and advise user
case ":$PATH:" in
    *:"$INSTALL_DIR":*)
        echo "Kedvio is in your PATH."
        ;;
    *)
        echo ""
        echo "Notice: $INSTALL_DIR is not in your current PATH."
        echo "Add it to your shell configuration (e.g. ~/.zshrc):"
        echo "  export PATH=\"$INSTALL_DIR:\$PATH\""
        echo ""
        ;;
esac

echo "Run 'kedvio --help' to get started, or 'kedvio plan' to inspect setup actions."

}

main
