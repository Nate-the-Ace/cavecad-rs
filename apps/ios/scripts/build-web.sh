#!/bin/bash
# Builds apps/web and copies the bundle into apps/ios/Web (the app's offline copy of CaveCAD).
# Never ships dist/local: that is real cave data.
set -euo pipefail
export PATH=/opt/homebrew/bin:/opt/homebrew/opt/rustup/bin:$PATH
HERE="$(cd "$(dirname "$0")/.." && pwd)"
WEB="$HERE/../web"
( cd "$WEB" && npm run build )
rm -rf "$HERE/Web" "$WEB/dist/local"
mkdir -p "$HERE/Web"
cp -R "$WEB/dist/." "$HERE/Web/"
