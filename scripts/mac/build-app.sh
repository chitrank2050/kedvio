#!/bin/sh
# Build only an explicitly requested development app; no install or startup hook.
set -eu
repo=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
output=${1:?Usage: build-app.sh /absolute/new/Kedvio-Dev.app}
identity=${2:-com.kedvio.companion.dev}
case "$identity" in com.kedvio.companion.dev|com.kedvio.companion.test.*) ;; *) echo 'Use a development or isolated test identity' >&2; exit 1;; esac
case "$identity" in *[!a-zA-Z0-9.]*) echo 'Invalid bundle identity' >&2; exit 1;; esac
case "$output" in /*.app) ;; *) echo 'Choose an absolute .app destination' >&2; exit 1;; esac
if [ -e "$output" ]; then echo 'Destination exists; choose a fresh development bundle path' >&2; exit 1; fi
mkdir -p "$output/Contents/MacOS"
app="$repo/apps/kedvio-bar/Sources/KedvioBar"
swiftc -parse-as-library -O -target arm64-apple-macos14.0 \
  "$app"/*.swift "$app"/Models/*.swift "$app"/Services/*.swift "$app"/Views/*.swift \
  -o "$output/Contents/MacOS/KedvioBar"
cat > "$output/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$identity</string>
<key>CFBundleName</key><string>Kedvio Dev</string>
<key>CFBundleExecutable</key><string>KedvioBar</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSAppleEventsUsageDescription</key><string>Open the dashboard in Terminal only when you choose Dashboard.</string>
</dict></plist>
PLIST
codesign --force --sign - "$output"
printf 'Development bundle: %s\n' "$output"
