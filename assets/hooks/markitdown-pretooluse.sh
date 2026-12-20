#!/bin/bash
# BEGIN KEDVIO MANAGED: markitdown
# Intercepts document reads for Claude Code, converting to markdown via MarkItDown.
# Fast path: non-document files exit immediately (<5ms).

FILE="$1"
if [ -z "$FILE" ]; then
  exit 0
fi

EXT="${FILE##*.}"
case "$EXT" in
  pdf|docx|pptx|xlsx|PDF|DOCX|PPTX|XLSX)
    ;;
  *)
    cat "$FILE"
    exit 0
    ;;
esac

# Locate markitdown executable
MARKITDOWN="${KEDVIO_MARKITDOWN_BIN:-$HOME/Library/Application Support/Kedvio/tools/markitdown/current/venv/bin/markitdown}"
if [ ! -x "$MARKITDOWN" ]; then
  echo "kedvio: warning: markitdown binary not found or not executable at $MARKITDOWN" >&2
  cat "$FILE"
  exit 0
fi

# Determine cache directory
CACHE_DIR="${KEDVIO_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/Library/Caches}/Kedvio}/markitdown"
mkdir -p "$CACHE_DIR" 2>/dev/null

# MarkItDown version for cache invalidation
MARKITDOWN_VER="${KEDVIO_MARKITDOWN_VERSION:-0.1.10}"

# Fail-open if file cannot be read or is a directory
if [ -d "$FILE" ] || [ ! -r "$FILE" ]; then
  cat "$FILE" 2>/dev/null
  exit 0
fi

# Resolve absolute path
ABS_PATH=$(cd "$(dirname "$FILE")" 2>/dev/null && pwd)/$(basename "$FILE")

# Extract size and modification time (macOS stat -f, Linux stat -c)
STAT_INFO=$(stat -f "%z_%m" "$FILE" 2>/dev/null || stat -c "%s_%Y" "$FILE" 2>/dev/null || echo "0_0")

RAW_KEY="${ABS_PATH}:${STAT_INFO}:${MARKITDOWN_VER}"
if command -v shasum >/dev/null 2>&1; then
  CACHE_KEY=$(printf "%s" "$RAW_KEY" | shasum -a 256 | awk '{print $1}')
elif command -v md5 >/dev/null 2>&1; then
  CACHE_KEY=$(md5 -q -s "$RAW_KEY")
elif command -v sha256sum >/dev/null 2>&1; then
  CACHE_KEY=$(printf "%s" "$RAW_KEY" | sha256sum | awk '{print $1}')
else
  CACHE_KEY=$(printf "%s" "$RAW_KEY" | tr '/: ' '____')
fi

CACHE_FILE="$CACHE_DIR/${CACHE_KEY}.md"

# Cache hit
if [ -f "$CACHE_FILE" ]; then
  cat "$CACHE_FILE"
  exit 0
fi

# Convert via markitdown with fail-open fallback
TEMP_OUTPUT="$CACHE_DIR/tmp_${CACHE_KEY}_$$.md"
if "$MARKITDOWN" "$FILE" > "$TEMP_OUTPUT" 2>/dev/null; then
  mv -f "$TEMP_OUTPUT" "$CACHE_FILE"
  cat "$CACHE_FILE"
else
  rm -f "$TEMP_OUTPUT"
  echo "kedvio: warning: markitdown conversion failed for $FILE; passing original file through" >&2
  cat "$FILE"
fi
# END KEDVIO MANAGED: markitdown
