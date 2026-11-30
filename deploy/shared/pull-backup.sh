#!/usr/bin/env bash
# Nightly pull of CaveCAD from the shared host to a home server (the shared host cannot reach in, so home pulls).
# Installed on the Proxmox host as /usr/local/bin/cavecad-pull-backup, run by /etc/cron.d/cavecad-backup at 03:15,
# after the host's own 02:30 database copy (backup.mjs, BACKUP_KEEP=3 there to keep the host lean).
#
# Into $DEST (default /var/lib/cavecad-backup):
#   db/        every dated database copy the host made; kept $KEEP_DAYS days here (the long history lives here)
#   files/     mirror of scans/ and captures/; a file removed or replaced on the host moves to deleted/<date>/
#   deleted/   those older versions, kept $KEEP_DAYS days
#   keys/      pass-key.json and .env (mode 600): without them a restore signs everyone out / sends no email
#   pull.log   one line per run
set -euo pipefail
HOST=${CAVECAD_BACKUP_HOST:-cavecadc@apple-nyc1.cloudhosting.net}
PORT=${CAVECAD_BACKUP_PORT:-722}
KEY=${CAVECAD_BACKUP_KEY:-/root/.ssh/cavecad_pinwheel_backup}
APP=${CAVECAD_BACKUP_APP:-cavecad}
DEST=${CAVECAD_BACKUP_DEST:-/var/lib/cavecad-backup}
KEEP_DAYS=${CAVECAD_BACKUP_KEEP_DAYS:-90}
TODAY=$(date +%F)
SSH="ssh -p $PORT -i $KEY -o IdentitiesOnly=yes -o BatchMode=yes -o ConnectTimeout=30"

umask 077
mkdir -p "$DEST"/{db,files,deleted,keys}
log() { echo "$(date '+%F %T') $*" >> "$DEST/pull.log"; }
trap 'log "FAILED (line $LINENO)"' ERR

# the dated database copies (never --delete: the host keeps only a few, this keeps the history)
rsync -a -e "$SSH" "$HOST:$APP/data/backups/" "$DEST/db/"
# scans and captures: mirror, but keep what changed or went away
rsync -a --delete --backup --backup-dir="$DEST/deleted/$TODAY" -e "$SSH" \
  "$HOST:$APP/data/scans" "$HOST:$APP/data/captures" "$DEST/files/"
rsync -a -e "$SSH" "$HOST:$APP/data/pass-key.json" "$HOST:$APP/.env" "$DEST/keys/"

find "$DEST/db" -name 'cavecad-*.sqlite' -mtime +"$KEEP_DAYS" -delete
find "$DEST/deleted" -mindepth 1 -maxdepth 1 -type d -mtime +"$KEEP_DAYS" -exec rm -rf {} +

NEWEST=$(ls -1 "$DEST/db" | tail -1)
log "ok newest=$NEWEST db=$(ls -1 "$DEST/db" | wc -l) size=$(du -sh "$DEST" | cut -f1)"
