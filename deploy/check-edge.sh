#!/usr/bin/env bash
# Checks the edge after deployment: the app is public (200 signed out), forged identity headers mean
# nothing, icons and the regular desktop installers are public, updates and test builds need a session, the desktop API host refuses requests without a token.
# Usage: check-edge.sh [site-url] [api-url]   (default https://cavecad.com; the api. check is skipped when no
# second address is given and the site is not cavecad.com)
set -u
SITE=${1:-https://cavecad.com}
API=${2:-}
[ -z "$API" ] && [ "$SITE" = https://cavecad.com ] && API=https://api.cavecad.com
bad=0
code=$(curl -s -o /dev/null -w '%{http_code}' $SITE/)
[ "$code" = 200 ] || { echo "FAIL signed-out app: got $code"; bad=1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -H 'Remote-Email: nathan@example.com' -H 'X-Cave-Gate: x' $SITE/api/me)
[ "$code" = 401 ] || { echo "FAIL forged header: got $code"; bad=1; }
code=$(curl -s -o /dev/null -w '%{http_code}' $SITE/apple-touch-icon.png)
[ "$code" = 200 ] || { echo "FAIL icon: got $code"; bad=1; }
# the regular installers are public (free users get the desktop app); a file the list does not name is not there,
# and test builds still ask for a sign-in
code=$(curl -s -o /dev/null -w '%{http_code}' $SITE/downloads/x)
[ "$code" = 404 ] || { echo "FAIL signed-out download of an unlisted file: got $code"; bad=1; }
code=$(curl -s -o /dev/null -w '%{http_code}' $SITE/downloads/dev/x)
[ "$code" = 302 ] || { echo "FAIL signed-out test build: got $code"; bad=1; }
code=$(curl -s -o /dev/null -w '%{http_code}' $SITE/api/desktop-update/darwin/aarch64/0.0.1)
[ "$code" = 401 ] || { echo "FAIL signed-out update check: got $code"; bad=1; }
if [ -n "$API" ]; then
  code=$(curl -s -o /dev/null -w '%{http_code}' $API/api/me)
  [ "$code" = 401 ] || { echo "FAIL api. without a token: got $code"; bad=1; }
fi
csp=$(curl -sI $SITE/signin | grep -i '^content-security-policy:')
case "$csp" in *script-src*) case "$csp" in *unsafe-inline*) ;; *) echo "FAIL /signin CSP blocks inline scripts: $csp"; bad=1 ;; esac ;; esac
[ $bad = 0 ] && echo 'edge: all ok'
exit $bad
