# CaveCAD on shared hosting (cPanel "Setup Node.js App")

The self-hosted setup (Proxmox container, Caddy edge, systemd) is in `deploy/README.md`. This is the same
server on a shared host. The code is the same; only how it is built, started and backed up differs.

DNS and Cloudflare (what to check and change to point cavecad.com here, and the cutover order): `deploy/shared/CLOUDFLARE.md`.

## What the host must give you (check before you buy)

| Need | Why | Check |
|---|---|---|
| Node 22.13 or newer in the Node.js selector (24 best) | `node:sqlite` is the database; the server has no other dependencies | selector lists 22 or 24 |
| SSH (or Git deploy) | `deploy/shared/deploy.sh` uses rsync over SSH | "SSH access" on the plan |
| Cron jobs | nightly backup | cPanel > Cron Jobs |
| Outbound HTTPS | sign-in codes go out through the Apps Script mailer (script.google.com) and Google sign-in | `curl -sI https://script.google.com` over SSH |
| Free SSL (AutoSSL / Let's Encrypt) for cavecad.com | the session cookie is `__Host-` and needs https | cPanel > SSL/TLS Status |
| Disk | database + scans (25 MB per page max); installers are not stored (GitHub release links) | ask for quota |
| Request body limit of at least 30 MB | scan pages upload up to 25 MB | host's `LimitRequestBody` / proxy limit |

Live co-editing rooms need responses that stay open. Shared hosts usually cannot, so set `STREAM_MODE=poll`
(below): the app then asks for new entries every few seconds instead. Everything else works the same.

## What changed in the code for this

- `npm run build` in `apps/server` strips the types into `dist/` (plain JavaScript, no dependency), so the
  host's Node need not support TypeScript. `dist/app.js` is the Passenger startup file.
- The server reads `.env` beside `app.js` (cPanel has no EnvironmentFile). Real environment variables win.
- Under Passenger it listens where Passenger says. `GET /healthz` answers `{"ok":true,"node":...,"streams":...}`.
- `STREAM_MODE=poll`: a room stream sends what is missing, then `live`, then ends; the app reconnects (it
  already does). Nothing is held in memory, so it is also safe if the host runs two processes.
- `CLIENT_IP_HEADER` picks where the visitor's address comes from for the sign-in limits.
- `dist/backup.mjs` replaces the systemd backup timer (run from cron). `dist/make-pass-key.mjs` makes the pass key of a new install.

## First deploy

1. **cPanel > Setup Node.js App > Create**: Node 22/24, mode Production, Application root `cavecad`,
   Application URL `cavecad.com`, startup file `app.js`. Leave the environment variables empty (use `.env`).
2. Point cavecad.com at the host (DNS A record) and turn on AutoSSL. Subdomains are unlimited, so:
   - `www.cavecad.com`: a cPanel redirect (cPanel > Redirects) to https://cavecad.com.
   - `auth.cavecad.com`: a cPanel redirect to https://cavecad.com/signin (the old sign-in address).
   - **`api.cavecad.com`: keep it, and it must be the real app, not a redirect.** Desktop apps already installed
     ask `https://api.cavecad.com/api/desktop-update/...` for updates and sign in through it; a redirect breaks
     the sign-in POST (CORS preflight). Two ways, in order of preference:
     1. Ask the host whether Setup Node.js App can attach a second domain to the same app (one process).
     2. Otherwise create a second Node.js App for `api.cavecad.com` (own app root, e.g. `cavecad-api`, same
        code, startup file `app.js`) whose `.env` has the same `PUBLIC_URL`, `DB_PATH` and `PASS_KEY_FILE`
        (absolute paths into the main app's `data/`). Two processes share the SQLite file safely, but only with
        `STREAM_MODE=poll` (live mode keeps streams in each process's memory). Deploy both with `deploy.sh`.
   New desktop builds may use either host (`ACCOUNT_BASE=https://cavecad.com` or `https://api.cavecad.com`); keep
   `api.` running for as long as older installs exist.
   - Use a `test.` subdomain for the throwaway `hostcheck` app, and `staging.` (its own database) for trying
     builds before they go live.
3. Upload: `bash deploy/shared/deploy.sh user@host cavecad` (builds the server, downloads the newest `web.yml`
   artifact, rsyncs, restarts). It never overwrites `.env`, `data/` or `downloads/`.
4. On the host create `~/cavecad/.env` (mode 600), starting from `apps/server/.env.example`:

       PUBLIC_URL=https://cavecad.com
       ADMIN_EMAIL=...
       CODE_SECRET=<32+ random characters, generated on the host, never pasted into chat>
       MAILER_URL=...   MAILER_KEY=...
       FEEDBACK_ENDPOINT=...   FEEDBACK_KEY=...   # feedback relay; server-side only
       DB_PATH=data/cavecad.sqlite
       PASS_KEY_FILE=data/pass-key.json
       DIST_DIR=web
       DOWNLOADS_DIR=downloads
       STREAM_MODE=poll
       GOOGLE_CLIENT_ID=...   GOOGLE_CLIENT_SECRET=...     (optional; redirect URI https://cavecad.com/auth/google/callback)

5. The pass key (`data/pass-key.json`; the server will not start without it):
   - moving the live site: copy the old server's file (next section), so every issued pass stays valid;
   - a new install such as `staging.`: on the host, `cd ~/cavecad && node make-pass-key.mjs data/pass-key.json`. It
     prints `VITE_PASS_PUBLIC_KEY=...`, which that site's web build must carry (a different key from the live site's).
   Then move the data (next section) and **Restart** in Setup Node.js App (or the deploy script does it).
6. Verify: `curl https://cavecad.com/healthz`, then `bash deploy/check-edge.sh https://cavecad.com https://api.cavecad.com` (the second address checks that `api.` refuses requests without a token).
7. Visitor address: sign-in limits need each visitor's real address. Request a sign-in code from two networks
   (e.g. phone data and Wi-Fi). If the second is refused as too many requests, the host's front server is not
   passing the address in `x-forwarded-for`: set `CLIENT_IP_HEADER` to the header it does set
   (`x-real-ip`, `cf-connecting-ip`, ...) or `socket`. Ask the host's support which one if unsure.


**Trap (2026-11-30):** create `staging.` as a real *subdomain* with its own document root, never an alias
(parked domain) of the main site. As an alias it shares `public_html/.htaccess` with the live app, cPanel writes
both apps' Passenger blocks there, the last one wins for both names, and destroying one app removes both blocks.
Fix: `uapi SubDomain addsubdomain domain=staging rootdomain=cavecad.com dir=staging.cavecad.com`, then
`cloudlinux-selector create --json --interpreter nodejs --version 26.13.1 --app-root <dir> --domain <name> --app-uri ""
--app-mode production --startup-file app.js` (destroy keeps the app's files). Check: one node process per app root.

## Moving the data from the old server (keep the keys, or everyone is signed out)

On CT 209, stop `cavecad-server`, then copy to `~/cavecad/data/` on the host:

- a fresh database copy: `node dist/backup.mjs` equivalent, or `sqlite3 /var/lib/cavecad/cavecad.sqlite ".backup out.sqlite"`
  (rename to `cavecad.sqlite`; do not copy the live `-wal` files)
- `pass-key.json` (same key: the web build's `PASS_PUBLIC_KEY` and every issued pass stay valid)
- `scans/`, `captures/`, and `downloads/` (or rerun `update-downloads.sh` in links mode, below)

Use the same `CODE_SECRET` only if you want emailed codes in flight to survive; it is fine to make a new one.
Switch DNS last, after step 6 passes against the host's temporary URL or an `/etc/hosts` override.

## Every day

- Update the web app or server: `bash deploy/shared/deploy.sh user@host cavecad`.
- Desktop installers stay on the GitHub release (the repo is public), not on the host. After each `desktop.yml`
  build: `CAVECAD_LINKS=1 CAVECAD_SHARED_HOST=user@host CAVECAD_SHARED_DIR=/home/user/cavecad/downloads deploy/update-downloads.sh`
  (dev channel: add `--dev`). It sends only two small JSON lists with a `baseUrl`; the site still asks people to
  sign in, then redirects them to the release file, and the desktop updater is given the release URL.
  The release files themselves are public once someone has the link.
- Off-site copy (set up 2026-11-30; retention set by Nathan the same day): the Proxmox host pulls the shared host
  every night at 03:15 (`deploy/shared/pull-backup.sh` as `/usr/local/bin/cavecad-pull-backup`,
  `deploy/shared/cavecad-backup.cron` as `/etc/cron.d/cavecad-backup`, its own key `/root/.ssh/cavecad_pinwheel_backup`
  authorized in cPanel). Into `/var/lib/cavecad-backup`: `daily/<date>/`, a whole snapshot (the host's newest checked
  database copy, scans, captures, `keys/` with `pass-key.json` and `.env`, `SNAPSHOT.txt`), the last 7 kept; and
  `monthly/<YYYY-MM>/`, the month's first snapshot, kept for good. Unchanged files are hard links between snapshots,
  so a week costs about one copy. A snapshot whose database fails `integrity_check` is never kept. Check `pull.log`.
  Restoring: stop the app, put a snapshot's `cavecad.sqlite`, `scans/`, `captures/` into the host's `data/` and
  `keys/pass-key.json` beside them, then restart (Setup Node.js App, or `touch tmp/restart.txt`).
- Backup, cron at 02:30:
  `30 2 * * * /home/USER/nodevenv/cavecad/22/bin/node /home/USER/cavecad/backup.mjs`
  (the path is shown at the top of the Node.js App page). Copy `data/backups/` off the host now and then:
  shared-host backups are the host's, not yours.

## Limits to know

- One process: do not scale the Node app to several workers in `STREAM_MODE=live`; poll mode is fine.
- Shared hosts may stop an idle app; the first request after that waits a few seconds while it starts.
- CPU/memory caps (CloudLinux LVE) apply: a big scan upload or a long room catch-up can hit them. If the host
  kills the app, see its error log under the app root (`stderr.log`).
- Security headers that Caddy's `hardening` snippet added at the edge are not there. The app sets its own
  (sign-in CSP, `X-Frame-Options`); add HSTS and `nosniff` in the host's `.htaccess` if it allows.
