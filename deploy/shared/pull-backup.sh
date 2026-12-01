#!/usr/bin/env bash
# Nightly pull of CaveCAD from the shared host to a home server (the shared host cannot reach in, so home pulls).
# Installed on the Proxmox host as /usr/local/bin/cavecad-pull-backup, run by /etc/cron.d/cavecad-backup at 03:15,
# after the host's own 02:30 database copy (backup.mjs, BACKUP_KEEP=3 there to keep the host lean).
#
# Retention (Nathan, 2026-11-30): a full snapshot every day, the last 7 kept; and the first snapshot of each month
# kept for good ("deep storage", to roll back far). Each snapshot is a whole, self-contained copy:
#   <dest>/daily/<YYYY-MM-DD>/   cavecad.sqlite  scans/  captures/  keys/{pass-key.json,.env}  SNAPSHOT.txt
#   <dest>/monthly/<YYYY-MM>/    the same, the first day's snapshot of that month
# Files that did not change since the day before are hard links to it, so a week of dailies costs about one copy
# plus what changed. Restore = copy a snapshot's files back (deploy/shared/README.md, "Restoring").
set -euo pipefail
HOST=${CAVECAD_BACKUP_HOST:-cavecadc@apple-nyc1.cloudhosting.net}
PORT=${CAVECAD_BACKUP_PORT:-722}
KEY=${CAVECAD_BACKUP_KEY:-/root/.ssh/cavecad_pinwheel_backup}
APP=${CAVECAD_BACKUP_APP:-cavecad}
DEST=${CAVECAD_BACKUP_DEST:-/var/lib/cavecad-backup}
KEEP_DAILY=${CAVECAD_BACKUP_KEEP_DAILY:-7}
KEEP_MONTHLY=${CAVECAD_BACKUP_KEEP_MONTHLY:-0} # 0 keeps every monthly copy
TODAY=$(date +%F)
MONTH=$(date +%Y-%m)
SSH="ssh -p $PORT -i $KEY -o IdentitiesOnly=yes -o BatchMode=yes -o ConnectTimeout=30"

umask 077
mkdir -p "$DEST/daily" "$DEST/monthly"
log() { echo "$(date '+%F %T') $*" >> "$DEST/pull.log"; }
trap 'log "FAILED (line $LINENO)"; rm -rf "$DEST/daily/.$TODAY.part"' ERR

PREV=$(ls -1d "$DEST"/daily/????-??-?? 2>/dev/null | grep -v "/$TODAY\$" | tail -1 || true)
WORK="$DEST/daily/.$TODAY.part"
rm -rf "$WORK"
mkdir -p "$WORK/keys"

# the newest database copy the host made (a whole, checked file: backup.mjs runs VACUUM INTO and an integrity check)
NEWEST=$($SSH "$HOST" "ls -1 $APP/data/backups/cavecad-*.sqlite 2>/dev/null | tail -1")
[ -n "$NEWEST" ] || { log "FAILED: no database copy on the host"; exit 1; }
rsync -a ${PREV:+--link-dest="$PREV"} -e "$SSH" "$HOST:$NEWEST" "$WORK/cavecad.sqlite"
rsync -a ${PREV:+--link-dest="$PREV"} -e "$SSH" "$HOST:$APP/data/scans" "$HOST:$APP/data/captures" "$WORK/"
rsync -a ${PREV:+--link-dest="$PREV/keys"} -e "$SSH" "$HOST:$APP/data/pass-key.json" "$HOST:$APP/.env" "$WORK/keys/"

# a snapshot must hold a readable database before it replaces anything
if command -v sqlite3 > /dev/null; then
  [ "$(sqlite3 "$WORK/cavecad.sqlite" 'pragma integrity_check')" = ok ] || { log "FAILED: database copy not ok"; exit 1; }
fi
{
  echo "CaveCAD snapshot $TODAY"
  echo "database: $(basename "$NEWEST") ($(du -h "$WORK/cavecad.sqlite" | cut -f1))"
  echo "scans: $(find "$WORK/scans" -type f 2>/dev/null | wc -l) files, captures: $(find "$WORK/captures" -type f 2>/dev/null | wc -l) files"
} > "$WORK/SNAPSHOT.txt"

rm -rf "$DEST/daily/$TODAY"
mv "$WORK" "$DEST/daily/$TODAY"

# the month's first snapshot goes to deep storage (hard links: no second copy of unchanged files)
if [ ! -d "$DEST/monthly/$MONTH" ]; then
  cp -al "$DEST/daily/$TODAY" "$DEST/monthly/.$MONTH.part" && mv "$DEST/monthly/.$MONTH.part" "$DEST/monthly/$MONTH"
  log "monthly copy $MONTH kept"
fi

# retention: the newest dailies, and (if set) the newest monthlies
ls -1d "$DEST"/daily/????-??-?? | head -n -"$KEEP_DAILY" | xargs -r rm -rf
if [ "$KEEP_MONTHLY" -gt 0 ]; then ls -1d "$DEST"/monthly/????-?? | head -n -"$KEEP_MONTHLY" | xargs -r rm -rf; fi

log "ok $TODAY db=$(basename "$NEWEST") dailies=$(ls -1d "$DEST"/daily/????-??-?? | wc -l) monthlies=$(ls -1d "$DEST"/monthly/????-?? 2>/dev/null | wc -l) size=$(du -sh "$DEST" | cut -f1)"
