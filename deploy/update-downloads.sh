#!/usr/bin/env bash
# Copies the newest desktop build (GitHub release desktop-latest) to the CaveCAD server's downloads folder:
# the installers (downloads.json) and the desktop app's own updates (update.json, from the release's
# latest.json: per platform the update file and its signature, which the app checks before installing).
# Run on the Mac after desktop.yml succeeds: deploy/update-downloads.sh
# Away from home, reach the server through Tailscale: CAVECAD_SSH_JUMP=nathan@media-vm deploy/update-downloads.sh
# Test builds (desktop.yml run with channel=dev, release desktop-dev): deploy/update-downloads.sh --dev puts them in
# /var/lib/cavecad/downloads-dev, which only admins can download from or update to.
set -euo pipefail
TAG=desktop-latest
DEST=/var/lib/cavecad/downloads
if [ "${1:-}" = "--dev" ]; then TAG=desktop-dev; DEST=/var/lib/cavecad/downloads-dev; fi
JUMP=(${CAVECAD_SSH_JUMP:+-J "$CAVECAD_SSH_JUMP"})
REPO=Nate-the-Ace/cavecad-rs
export LINKS_BASE=${CAVECAD_LINKS:+https://github.com/$REPO/releases/download/$TAG/}
WORK=$(mktemp -d)
if [ -n "${CAVECAD_LINKS:-}" ]; then
  # Links mode: the installers stay on the GitHub release (public repo) and the site sends signed-in people there.
  # Only latest.json is downloaded; empty files stand in for the installers so the lists below are built the
  # same way, and both lists get a baseUrl. Nothing big goes to the server.
  gh release download "$TAG" -R "$REPO" -D "$WORK" --pattern 'latest.json' || true
  gh release view "$TAG" -R "$REPO" --json assets -q '.assets[].name' | grep -E '\.(dmg|exe|msi|AppImage|deb|rpm|app\.tar\.gz)$' | while read -r n; do : > "$WORK/$n"; done
else
gh release download "$TAG" -R "$REPO" -D "$WORK" --pattern '*.dmg' --pattern '*-setup.exe' --pattern '*.msi' --pattern '*.AppImage' --pattern '*.deb' --pattern '*.rpm' --pattern '*.app.tar.gz' --pattern 'latest.json'
fi
cd "$WORK"
if [ -f latest.json ]; then
  python3 - <<'PY'
import json, os, urllib.parse
latest = json.load(open('latest.json'))
platforms = {}
for key, p in latest.get('platforms', {}).items():
    name = urllib.parse.unquote(p['url'].rsplit('/', 1)[-1])
    if os.path.isfile(name) and p.get('signature'):
        platforms[key] = {'file': name, 'signature': p['signature']}
# Windows: the setup .exe is the installer most people use (the .msi is for managed PCs), so an update replaces
# like with like; Linux: only the AppImage can replace itself
for plain, preferred in (('windows-x86_64', 'windows-x86_64-nsis'), ('linux-x86_64', 'linux-x86_64-appimage')):
    if preferred in platforms:
        platforms[plain] = platforms[preferred]
base = os.environ.get('LINKS_BASE', '')
json.dump({**({'baseUrl': base} if base else {}), 'version': latest['version'], 'notes': latest.get('notes', ''), 'pubDate': latest.get('pub_date', ''), 'platforms': platforms}, open('update.json', 'w'))
print('update:', latest['version'], sorted(platforms))
PY
  rm latest.json
else
  echo 'no latest.json on the release: no update offered (was the build signed?)'
fi
# the newest version of each kind: the release keeps older builds' files beside the new ones
pick() { ls $1 2>/dev/null | sort -V | tail -1; }
VERSION=$(pick '*.dmg' | sed -E 's/^CaveCAD_([^_]+)_.*/\1/')
BASEJSON=${LINKS_BASE:+\"baseUrl\":\"$LINKS_BASE\",}
cat > downloads.json <<JSON
{${BASEJSON}"version":"$VERSION","builtAt":"$(date -u +%Y-%m-%dT%H:%M:%SZ)","files":{"mac":"$(pick '*.dmg')","windows":"$(pick '*-setup.exe')","windowsMsi":"$(pick '*.msi')","linuxAppImage":"$(pick '*.AppImage')","linuxDeb":"$(pick '*.deb')","linuxRpm":"$(pick '*.rpm')"}}
JSON
find . -maxdepth 1 -type f -size 0 -delete 2>/dev/null || true  # (links mode: the empty stand-ins are not sent)
COPYFILE_DISABLE=1 tar -czf /tmp/cavecad-downloads.tgz .
if [ -n "${CAVECAD_SHARED_HOST:-}" ]; then
  # Shared host: CAVECAD_SHARED_HOST=user@host CAVECAD_SHARED_DIR=/home/user/cavecad/downloads (the dev channel
  # goes to <dir>-dev). Plain ssh and tar, no root.
  SDIR=${CAVECAD_SHARED_DIR:?set CAVECAD_SHARED_DIR to the downloads folder on the host}
  [ "$TAG" = desktop-dev ] && SDIR=$SDIR-dev
  scp -q /tmp/cavecad-downloads.tgz "$CAVECAD_SHARED_HOST:/tmp/cavecad-d.tgz"
  ssh "$CAVECAD_SHARED_HOST" "D='$SDIR' && mkdir -p \$D.new && tar -xzf /tmp/cavecad-d.tgz -C \$D.new && rm /tmp/cavecad-d.tgz && rm -rf \$D.old && { [ -d \$D ] && mv \$D \$D.old || true; } && mv \$D.new \$D"
  rm -rf "$WORK" /tmp/cavecad-downloads.tgz
  echo "downloads ($TAG -> $CAVECAD_SHARED_HOST:$SDIR): $VERSION"
  exit 0
fi
scp -q ${JUMP[@]+"${JUMP[@]}"} /tmp/cavecad-downloads.tgz root@192.168.86.10:/tmp/
ssh ${JUMP[@]+"${JUMP[@]}"} root@192.168.86.10 "pct push 209 /tmp/cavecad-downloads.tgz /tmp/d.tgz && rm /tmp/cavecad-downloads.tgz && pct exec 209 -- bash -c 'D=$DEST && mkdir -p \$D.new && tar -xzf /tmp/d.tgz -C \$D.new 2>/dev/null && rm /tmp/d.tgz && rm -rf \$D.old && { [ -d \$D ] && mv \$D \$D.old || true; } && mv \$D.new \$D && chown -R cavecad:cavecad \$D'"
rm -rf "$WORK" /tmp/cavecad-downloads.tgz
echo "downloads ($TAG -> $DEST): $VERSION"
