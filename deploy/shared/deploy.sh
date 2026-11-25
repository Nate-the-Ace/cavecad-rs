#!/usr/bin/env bash
# Uploads CaveCAD to a shared host over SSH/rsync and restarts it. Never touches .env, data/ or downloads/ on the host.
#   deploy/shared/deploy.sh user@host ~/cavecad [path-to-web-dist]
# Without a web dist it downloads the newest `web` workflow artifact (GitHub build with the secrets in it).
# The host app root (second argument) is the folder set as "Application root" in Setup Node.js App; it holds
# app.js, server/, web/, .env and data/. Run `bash deploy/shared/deploy.sh` once the first time after creating the app.
set -euo pipefail
TARGET=${1:?usage: deploy.sh user@host remote-app-dir [web-dist]}
APP=${2:?usage: deploy.sh user@host remote-app-dir [web-dist]}
REPO_ROOT=$(cd "$(dirname "$0")/../.." && pwd)
WEB=${3:-}
if [ -z "$WEB" ]; then
  RUN=$(gh run list -w web.yml -s success -L 1 --json databaseId -q '.[0].databaseId')
  [ -n "$RUN" ] || { echo 'no successful web.yml run: gh workflow run web.yml' >&2; exit 1; }
  WEB=$(mktemp -d)
  gh run download "$RUN" -n cavecad-web -D "$WEB"
fi
[ -f "$WEB/index.html" ] || { echo "no index.html in $WEB" >&2; exit 1; }
[ ! -e "$WEB/local" ] || { echo "$WEB/local is real cave data and must never ship" >&2; exit 1; }

(cd "$REPO_ROOT/apps/server" && node scripts/build.mjs 2>/dev/null)
rsync -az --delete --exclude .env --exclude data/ --exclude web/ --exclude downloads/ --exclude tmp/ "$REPO_ROOT/apps/server/dist/" "$TARGET:$APP/"
rsync -az --delete "$WEB/" "$TARGET:$APP/web/"
# Passenger restarts the app when this file is touched
ssh "$TARGET" "mkdir -p '$APP/tmp' && touch '$APP/tmp/restart.txt'"
echo "deployed to $TARGET:$APP"
