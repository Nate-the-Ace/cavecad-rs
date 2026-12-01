#!/usr/bin/env bash
# Writes the shared host's .env from the old server's /etc/cavecad/server.env without showing any value:
# the secrets (mailer, Google sign-in, CODE_SECRET) go server to server through this pipe, and only the
# setting names are printed. Paths are replaced with the shared host's. Keeps an existing .env as .env.bak.
#   deploy/shared/copy-env.sh [proxmox-ssh] [shared-host-ssh] [remote-app-dir]
set -euo pipefail
PROX=${1:-root@192.168.86.10}
HOST=${2:-pinwheel}
APP=${3:-cavecad}
KEEP='^(ADMIN_EMAIL|CODE_SECRET|MAILER_URL|MAILER_KEY|FEEDBACK_ENDPOINT|FEEDBACK_KEY|GOOGLE_CLIENT_ID|GOOGLE_CLIENT_SECRET|PUBLIC_URL)='

ssh "$PROX" "pct exec 209 -- cat /etc/cavecad/server.env" \
  | grep -E "$KEEP" \
  | ssh "$HOST" "cd $APP && umask 077 && { [ ! -f .env ] || cp .env .env.bak; } && cat > .env && printf '%s\n' DB_PATH=data/cavecad.sqlite PASS_KEY_FILE=data/pass-key.json DIST_DIR=web DOWNLOADS_DIR=downloads STREAM_MODE=poll >> .env && chmod 600 .env && cut -d= -f1 .env"
