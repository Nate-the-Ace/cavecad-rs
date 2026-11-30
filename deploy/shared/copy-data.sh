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
echo "copied"
