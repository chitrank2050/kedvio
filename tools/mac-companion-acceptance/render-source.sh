#!/bin/sh
# Render actual SwiftUI source with invented data; no runtime package or screenshot service.
set -eu
repo=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
output=${1:?Usage: render-source.sh /absolute/new-preview-directory}
case "$output" in /*) ;; *) echo 'Choose an absolute new directory' >&2; exit 1;; esac
[ ! -e "$output" ] || { echo 'Destination exists; choose a new directory' >&2; exit 1; }
scratch=$(mktemp -d "${TMPDIR:-/tmp}/kedvio-render.XXXXXX")
trap 'rm -rf "$scratch"' EXIT HUP INT TERM
app="$repo/apps/kedvio-bar/Sources/KedvioBar"
swiftc -parse-as-library -target arm64-apple-macos14.0 \
  "$app"/Models/*.swift "$app"/Services/*.swift "$app"/Views/*.swift \
  "$repo/tools/mac-companion-acceptance/render-source.swift" -o "$scratch/render"
"$scratch/render" "$output"
