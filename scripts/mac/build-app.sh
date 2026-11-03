#!/bin/sh
# Build only an explicitly requested development app; no install or startup hook.
set -eu
repo=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
output=${1:?Usage: build-app.sh /absolute/new/Kedvio-Dev.app ID /absolute/trusted/kedvio}
identity=${2:-com.kedvio.companion.dev}
seed=${3:?Provide the explicit trusted matching Rust engine; PATH is never searched}
case "$seed" in /*) ;; *) echo 'Choose an absolute trusted engine path' >&2; exit 1;; esac
[ -f "$seed" ] && [ -x "$seed" ] || { echo 'Trusted engine is not executable' >&2; exit 1; }
case "$identity" in com.kedvio.companion.dev|com.kedvio.companion.test.*) ;; *) echo 'Use a development or isolated test identity' >&2; exit 1;; esac
case "$identity" in *[!a-zA-Z0-9.]*) echo 'Invalid bundle identity' >&2; exit 1;; esac
case "$output" in /*.app) ;; *) echo 'Choose an absolute .app destination' >&2; exit 1;; esac
if [ -e "$output" ]; then echo 'Destination exists; choose a fresh development bundle path' >&2; exit 1; fi
scratch=$(mktemp -d "${TMPDIR:-/tmp}/kedvio-package.XXXXXX")
trap 'rm -rf "$scratch"' EXIT HUP INT TERM
mkdir -p "$scratch/home"
env HOME="$scratch/home" KEDVIO_ROOT="$scratch/state" "$seed" inspect --json > "$scratch/inspection.json"
python3 - "$scratch/inspection.json" "$seed" "$scratch/engine.json" <<'PY'
import hashlib,json,os,sys
from pathlib import Path
inspection=json.loads(Path(sys.argv[1]).read_text())
assert 'install-core' in inspection.get('management_actions',[]), 'Core does not advertise durable installation'
assert inspection['schema']==1 and inspection['management_schema']==1 and inspection['cache_schema']==1, 'Incompatible core schemas'
assert os.path.realpath(inspection['executable'])==os.path.realpath(sys.argv[2]), 'Core identity differs'
manifest={'schema':1,'sha256':hashlib.sha256(Path(sys.argv[2]).read_bytes()).hexdigest(),'core_version':inspection['core_version']}
Path(sys.argv[3]).write_text(json.dumps(manifest)+'\n')
PY
mkdir -p "$output/Contents/MacOS" "$output/Contents/Helpers" "$output/Contents/Resources"
cp "$seed" "$output/Contents/Helpers/kedvio"
cp "$scratch/engine.json" "$output/Contents/Resources/engine.json"
cmp "$seed" "$output/Contents/Helpers/kedvio"
python3 - "$output" <<'PY'
import hashlib,json,sys
from pathlib import Path
bundle=Path(sys.argv[1])
manifest=json.loads((bundle/'Contents/Resources/engine.json').read_text())
assert hashlib.sha256((bundle/'Contents/Helpers/kedvio').read_bytes()).hexdigest()==manifest['sha256'], 'Seed changed while packaging'
PY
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
