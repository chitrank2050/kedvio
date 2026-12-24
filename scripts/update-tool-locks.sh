#!/bin/sh
# Rewrites the exact package lists that Kedvio installs for its npm and pip tools.
# Run it after changing a tool's version in assets/catalog.toml. Needs uv and npm.
#
# Releases from the last 7 days are left out, so a hijacked release has time to be noticed.
# When Context7 itself is newer than that, only releases newer than Context7 are left out.
set -eu
cd "$(dirname "$0")/.."
locks=$PWD/assets/locks
before=$(python3 -c 'import datetime as d; print((d.datetime.now(d.timezone.utc) - d.timedelta(days=7)).strftime("%Y-%m-%dT00:00:00Z"))')
version() { sed -n "/^\[tools\.$1\]/,/^version/s/^version = \"\(.*\)\"/\1/p" assets/catalog.toml; }

python_lock() { # file, requirement
  printf '%s\n' "$2" | uv pip compile - --quiet --upgrade --universal --python-version 3.12 \
    --generate-hashes --no-annotate --no-strip-extras --exclude-newer "$before" \
    --only-binary :all: --no-binary proxy_tools \
    --custom-compile-command scripts/update-tool-locks.sh -o "$locks/$1"
}
python_lock markitdown.txt "markitdown[docx,pdf,pptx,xlsx]==$(version markitdown)"
python_lock serena.txt "serena-agent==$(version serena)"
# proxy_tools is published only as source, so building it needs setuptools.
python_lock python-build.txt setuptools

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
printf '{"name":"kedvio-context7","private":true}\n' > package.json
context7=$(cd "$locks/../.." && version context7)
released=$(npm view @upstash/context7-mcp time --json |
  python3 -c 'import json, sys; print(json.load(sys.stdin)[sys.argv[1]])' "$context7")
npm_before=$(printf '%s\n' "$before" "$released" | sort | tail -1)
npm install --package-lock-only --ignore-scripts --no-audit --no-fund --save-exact \
  --before "$npm_before" "@upstash/context7-mcp@$context7"
mkdir -p "$locks/context7"
cp package.json package-lock.json "$locks/context7/"
