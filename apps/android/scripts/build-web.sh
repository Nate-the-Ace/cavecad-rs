#!/usr/bin/env bash
# Builds apps/web and copies dist into the Android assets folder (git-ignored).
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
web="$here/../web"
export PATH="/opt/homebrew/opt/rustup/bin:/opt/homebrew/bin:$PATH"
(cd "$web" && npm run build)
rm -rf "$web/dist/local"   # real cave data, never shipped
assets="$here/app/src/main/assets"
rm -rf "$assets"
mkdir -p "$assets"
cp -R "$web/dist/." "$assets/"
echo "web bundle copied to $assets"
