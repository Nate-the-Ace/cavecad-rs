# Switching cavecad.com to the Pinwheel host

The runbook for the day of the switch. Background: `README.md` (the host), `CLOUDFLARE.md` (DNS). Written 2026-11-30.

**Done 2026-11-30, about 22:50 to 22:56 Pinwheel time.** The old server (CT 209 `cavecad-server`) is stopped but
intact; `cavecad.com` and `api.cavecad.com` are A records to 152.89.79.68 (DNS only) with AutoSSL certificates
(issued about a minute after the switch); `www`, `auth` and `cave.schonegg.stream` still redirect through the home
edge. Installers: the `desktop-latest` GitHub release was published and the host keeps only the two link lists.
Left for Nathan: sign in on the phone and the desktop app, and the two-network sign-in-code check (step 7 below).

Lessons: cPanel made `api.cavecad.com` a subdomain with its own folder even with "share document root" ticked;
its document root was then changed to `public_html` (Domains > Manage), so it runs the same app.

## Where things stand

- Pinwheel (`ssh pinwheel`, port 722): live app `~/cavecad` (cPanel Node app on `cavecad.com`, Node 26.13.1) with
  today's data, settings carried over from the old server; staging `~/cavecad-staging` on its own subdomain.
- Nightly: the host copies its database at 02:30; the Proxmox host pulls everything at 03:15.
- Cloudflare: `cavecad.com`, `api`, `www`, `auth` are DNS-only CNAMEs to `auth.schonegg.stream` (the home edge).
  Mail records stay as they are.
- The home edge (Caddy) proxies `cavecad.com` and `api.cavecad.com` to CT 209, and only redirects for `www`, `auth`,
  `cave.schonegg.stream` and `cave-api.schonegg.stream`.

## Decided by how the server works

- `api.cavecad.com` is the same app (the server has no host-specific handling): on Pinwheel it is an alias
  (parked domain) of `cavecad.com`, sharing its folder and so its app. (Staging must never be one; `api` should.)
- `www` and `auth` keep pointing at the home edge, which keeps redirecting them to `https://cavecad.com` (now Pinwheel).
  So the edge VM stays running; only CT 209's server stops. Moving those redirects off the edge (Cloudflare redirect
  rules need proxied records) is a later, separate step.
- DNS only (grey cloud), so Pinwheel's AutoSSL can issue the certificate. It can only do so once the records point at
  the host: expect a few minutes after the switch with a certificate warning. Pick a quiet time.

## Open choices (Nathan)

1. Desktop installers: copy the newest version onto the host (about 140 MB, stays behind sign-in, as today), or publish
   the GitHub releases and send only two small link lists (no space, but the installers become public).
2. When: a quiet time; the site is unavailable for roughly 10 minutes.

## Before the day (nothing public changes)

1. Push `feat/shared-hosting`, build the web app on GitHub from it (`gh workflow run web.yml --ref feat/shared-hosting`),
   deploy to both apps: `bash deploy/shared/deploy.sh pinwheel cavecad` and `... pinwheel cavecad-staging`.
2. Add `api.cavecad.com` in cPanel as an alias of `cavecad.com` (Domains, share the document root).
3. Downloads, per choice 1: `CAVECAD_SHARED_HOST=pinwheel CAVECAD_SHARED_DIR=/home/cavecadc/cavecad/downloads
   deploy/update-downloads.sh` (links mode adds `CAVECAD_LINKS=1`).
4. Rehearse: `curl --resolve cavecad.com:443:152.89.79.68 -k https://cavecad.com/healthz`, sign in through the host by
   address, open a cave.

## On the day (in this order)

1. Stop the old server so nothing is written there after the copy: on Proxmox, `pct exec 209 -- systemctl stop cavecad-server`.
   (`cavecad.com` shows an error from here until step 4.)
2. Final copy: `bash deploy/shared/copy-data.sh` (database snapshot, pass key, scans, captures; removes files no
   longer used). Then `bash deploy/shared/copy-env.sh` only if settings changed since.
3. Restart the host app: `ssh pinwheel 'touch ~/cavecad/tmp/restart.txt'`, check `/healthz` by address.
4. Cloudflare: change `cavecad.com` and `api` from CNAME `auth.schonegg.stream` to **A `152.89.79.68`, DNS only**
   (same minute). Leave `www`, `auth`, `staging` and the mail records alone.
5. cPanel, SSL/TLS Status: Run AutoSSL; wait until `cavecad.com` and `api.cavecad.com` show a valid certificate.
6. Check: `curl https://cavecad.com/healthz`, `bash deploy/check-edge.sh https://cavecad.com https://api.cavecad.com`,
   sign in on the phone and the desktop app, open Truitt, add a scan page, desktop update check, the Storage tab.
7. Visitor address (README step 7): ask for a sign-in code from phone data and from Wi-Fi; if the second is refused,
   set `CLIENT_IP_HEADER` in `~/cavecad/.env` and restart.

## Rolling back

Within the first minutes: put the two CNAMEs back to `auth.schonegg.stream` and start `cavecad-server` on CT 209.
After people have made edits on Pinwheel, copy the data back first (the reverse of `copy-data.sh`), or they are lost.
Keep CT 209 stopped but intact for a week.
