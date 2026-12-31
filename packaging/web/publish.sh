#!/usr/bin/env bash
# Put the web version into the folder of a GitHub Pages site, ready to look over and push:
#   packaging/web/publish.sh ~/my-site/tssolitaire
# Progress stays in each player's own browser: this build has no way to send it anywhere.
set -euo pipefail
cd "$(dirname "$0")/../.."
TO=${1:?which folder?}
[ -d "$(dirname "$TO")/.git" ] || { echo "$(dirname "$TO") is not a git repository"; exit 1; }
TSTRIO_DEVICE_ONLY=1 packaging/web/build.sh >/dev/null
if grep -qaE "$HOME/|\.local\.|10\.[0-9]+\.[0-9]+\.[0-9]+" -r target/web --include=*.js --include=*.html --include=*.json --include=*.wasm; then
  echo "something private is in target/web:"; grep -aoE "$HOME/.{0,40}|.{0,30}\.local\..{0,20}|10\.[0-9]+\.[0-9]+\.[0-9]+" -r target/web --include=*.js --include=*.html --include=*.json --include=*.wasm | head -5; exit 1
fi
mkdir -p "$TO"
rsync -a --delete target/web/ "$TO/"
echo "$TO: $(du -sh "$TO" | cut -f1)"
