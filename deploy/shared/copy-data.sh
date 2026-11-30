#!/usr/bin/env bash
# Copies CaveCAD's data from the old server (CT 209 on the Proxmox host) to the shared host, while the old
# server keeps running. Run it again at switchover (after stopping cavecad-server) for a final top-up.
#   deploy/shared/copy-data.sh [proxmox-ssh] [shared-host-ssh] [remote-app-dir]
# Copies: a consistent database snapshot (sqlite3 .backup, safe with WAL), pass-key.json (same key, so issued
# passes stay valid), scans/ and captures/. Not downloads (they stay on the GitHub release; see README).
set -euo pipefail
PROX=${1:-root@192.168.86.10}
HOST=${2:-pinwheel}
APP=${3:-cavecad}
CT=209
SRC=/var/lib/cavecad

echo "snapshot the database on CT $CT"
ssh "$PROX" "pct exec $CT -- bash -c 'rm -rf /tmp/cavecad-mig && mkdir -p /tmp/cavecad-mig && sqlite3 $SRC/cavecad.sqlite \".backup /tmp/cavecad-mig/cavecad.sqlite\" && sqlite3 /tmp/cavecad-mig/cavecad.sqlite \"pragma integrity_check\"'"

echo "stream to $HOST:$APP/data"
ssh "$HOST" "mkdir -p $APP/data"
ssh "$PROX" "pct exec $CT -- tar -czf - -C /tmp/cavecad-mig cavecad.sqlite -C $SRC pass-key.json scans captures" \
  | ssh "$HOST" "cd $APP/data && rm -f cavecad.sqlite-wal cavecad.sqlite-shm && tar -xzf - && chmod 600 pass-key.json && du -sh . && ls"

ssh "$PROX" "pct exec $CT -- rm -rf /tmp/cavecad-mig"

# a top-up adds files but never removes them: drop scan and capture files the copied database no longer uses
# (pages converted or removed on the old server since the last copy), so the host stays lean
ssh "$HOST" "cd $APP && ~/nodevenv/$APP/26/bin/node -e '
const { DatabaseSync } = require(\"node:sqlite\"); const fs = require(\"node:fs\");
const db = new DatabaseSync(\"data/cavecad.sqlite\", { readOnly: true });
let n = 0, bytes = 0;
for (const [dir, table] of [[\"data/scans\", \"cave_scans\"], [\"data/captures\", \"cave_captures\"]]) {
  if (!fs.existsSync(dir)) continue;
  const used = new Set(db.prepare(\"SELECT sha FROM \" + table).all().map((r) => r.sha));
  for (const f of fs.readdirSync(dir)) if (/^[0-9a-f]{64}$/.test(f) && !used.has(f)) { bytes += fs.statSync(dir + \"/\" + f).size; fs.rmSync(dir + \"/\" + f); n++; }
}
console.log(\"removed \" + n + \" unused files, \" + (bytes / 1e6).toFixed(1) + \" MB\");'"
echo "copied"
