#!/bin/sh
# System-framework integration checks, runnable with Command Line Tools alone.
set -eu
repo=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
scratch=$(mktemp -d "${TMPDIR:-/tmp}/kedvio-native-checks.XXXXXX")
trap 'rm -rf "$scratch"' EXIT HUP INT TERM
app="$repo/apps/kedvio-bar"
swiftc -parse-as-library -target arm64-apple-macos14.0 \
  "$app"/Sources/KedvioBar/Models/*.swift \
  "$app"/Sources/KedvioBar/Services/*.swift \
  "$app"/Sources/KedvioBar/Views/Components.swift \
  "$app"/Sources/KedvioBar/Views/MenuSummaryView.swift \
  "$app"/Tests/KedvioBarTests/*.swift -o "$scratch/checks"
"$scratch/checks"
