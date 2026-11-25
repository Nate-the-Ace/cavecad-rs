#!/usr/bin/env bash
# Run on the shared host over SSH: bash check.sh   Prints what CaveCAD needs to know about the host. Changes nothing.
# Then deploy app.js beside it as a throwaway Node.js App and run `node probe.mjs https://thatdomain` from your Mac.
say() { printf '\n== %s\n' "$1"; }
say "Node versions (need 22.13+; 24 best)"
{ command -v node; ls -d "$HOME"/nodevenv/*/* /opt/alt/alt-nodejs*/root/usr/bin/node 2>/dev/null; } | sort -u
for n in node "$HOME"/nodevenv/*/*/bin/node /opt/alt/alt-nodejs*/root/usr/bin/node; do
  [ -x "$(command -v "$n" 2>/dev/null || echo "$n")" ] || continue
  printf '%s -> ' "$n"; "$n" -e "let s='no';try{require('node:sqlite');s='yes'}catch{};console.log(process.version,'node:sqlite',s,'loadEnvFile',typeof process.loadEnvFile)" 2>&1 | tail -1
done
say "Tools"; for t in rsync git tar sqlite3 curl crontab; do printf '%-8s %s\n' "$t" "$(command -v $t || echo MISSING)"; done
say "Outbound HTTPS (mailer, Google sign-in)"
for u in https://script.google.com https://accounts.google.com https://github.com; do printf '%s ' "$u"; curl -s -o /dev/null -m 10 -w '%{http_code}\n' "$u" || echo FAIL; done
say "Disk / quota"; df -h "$HOME" | tail -1; quota -s 2>/dev/null | tail -2 || true
say "Limits (a CloudLinux LVE caps memory, processes, CPU)"
ulimit -a | grep -E 'processes|virtual|file size|open files'
[ -r /proc/self/cgroup ] && head -3 /proc/self/cgroup
command -v lvectl >/dev/null && lvectl list 2>&1 | head -3
say "Cron"; crontab -l 2>&1 | head -3
say "Shell / OS"; uname -sr; echo "$SHELL"
