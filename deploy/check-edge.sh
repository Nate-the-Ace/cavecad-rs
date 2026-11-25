#!/usr/bin/env bash
# Checks the edge after deployment: signed-out visitors are sent to /signin, forged identity headers mean
# nothing, icons are public, downloads need a session, the desktop API host refuses requests without a token.
# Usage: check-edge.sh [site-url] [api-url]   (default https://cavecad.com; the api. check is skipped when no
# second address is given and the site is not cavecad.com)
set -u
SITE=${1:-https://cavecad.com}
API=${2:-}
[ -z "$API" ] && [ "$SITE" = https://cavecad.com ] && API=https://api.cavecad.com
bad=0
code=$(curl -s -o /dev/null -w '%{http_code} %{redirect_url}' $SITE/)
case "$code" in 302\ $SITE/signin*) ;; *) echo "FAIL signed-out app: got $code"; bad=1 ;; esac
code=$(curl -s -o /dev/null -w '%{http_code}' -H 'Remote-Email: nathan@example.com' -H 'X-Cave-Gate: x' $SITE/api/me)
[ "$code" = 401 ] || { echo "FAIL forged header: got $code"; bad=1; }
code=$(curl -s -o /dev/null -w '%{http_code}' $SITE/apple-touch-icon.png)
[ "$code" = 200 ] || { echo "FAIL icon: got $code"; bad=1; }
code=$(curl -s -o /dev/null -w '%{http_code}' $SITE/downloads/x)
[ "$code" = 302 ] || { echo "FAIL signed-out download: got $code"; bad=1; }
if [ -n "$API" ]; then
  code=$(curl -s -o /dev/null -w '%{http_code}' $API/api/me)
  [ "$code" = 401 ] || { echo "FAIL api. without a token: got $code"; bad=1; }
fi
csp=$(curl -sI $SITE/signin | grep -i '^content-security-policy:')
case "$csp" in *script-src*) case "$csp" in *unsafe-inline*) ;; *) echo "FAIL /signin CSP blocks inline scripts: $csp"; bad=1 ;; esac ;; esac
[ $bad = 0 ] && echo 'edge: all ok'
exit $bad
