# Pointing cavecad.com (Cloudflare) at the shared host

Plan, not a record: nobody has looked at the Cloudflare account yet, and the dashboard names below are from
memory (Cloudflare moves things around). Everything under "Check first" is a fact to read off the dashboard,
not to assume. The server side is `deploy/shared/README.md`; this is only what changes at the DNS and edge.

## Today (what the repo says)

A Caddy edge VM (`deploy/Caddyfile.cave`, 192.168.86.13) gets TLS itself and proxies to the CaveCAD container
(CT 209, port 8787). It serves:

| Hostname | What it does now | After the move |
|---|---|---|
| `cavecad.com` | the app | the shared host |
| `api.cavecad.com` | the **real app** (desktop apps use it for sign-in and updates; no redirect) | the shared host, same app |
| `www.cavecad.com` | 301 to `https://cavecad.com{uri}` | Cloudflare redirect rule |
| `auth.cavecad.com` | 302 to `https://cavecad.com/signin` | Cloudflare redirect rule |
| `cave.schonegg.stream` | 301 to `https://cavecad.com{uri}` | Cloudflare redirect rule (if that domain is on Cloudflare) |
| `cave-api.schonegg.stream` | 308 to `https://api.cavecad.com{uri}` | same, **308** (keeps POST) |

The GitHub Pages site (`tools/pages-redirect`) only sends people to cavecad.com; it needs no change.

## Check first (read these off the Cloudflare dashboard)

1. **DNS records** for `cavecad.com` and every name above: type (A or CNAME), target, and the cloud (orange =
   proxied, grey = DNS only). If any is a CNAME to `*.cfargotunnel.com`, the edge uses a Cloudflare Tunnel and
   the record must be replaced, not edited.
2. **SSL/TLS mode** (Overview): Flexible, Full or Full (strict). It decides how the origin certificate must look.
3. **Rules already there**: Redirect Rules, Page Rules, Cache Rules, WAF custom rules, Rate Limiting, and whether
   **Bot Fight Mode** is on (Security > Bots).
4. **Records to leave alone**: MX, SPF/DKIM/DMARC TXT, site-verification TXT (Google, GitHub Pages). Sign-in mail
   goes out through the Apps Script mailer, not this domain, but do not touch mail records.
5. Whether `schonegg.stream` is in the same Cloudflare account, and who serves its redirects.
6. The shared host's **IP address**: `152.89.79.68` (Pinwheel, "NY 1", from their welcome email). cPanel's sidebar
   "Shared IP Address" says whether it is shared or dedicated.

## Pinwheel's welcome email: what we use

- **Do NOT change the nameservers.** The email tells you to point an existing domain at `ns1/ns2.pinwheelweb.dev`.
  cavecad.com stays on Cloudflare's nameservers; only records are added or changed there.
- Server IP `152.89.79.68` (NY 1) is the target of the `A` records (`staging`, later `@` and `api`).
- cPanel: use `https://152.89.79.68:2083/` (the emailed `:2082` address is plain http). Change the emailed password,
  turn on 2FA. Do not put the password in the repo, chat or `.env`.
- The emailed test address `http://152.89.79.68/~cavecadc/` serves static files only; a Node app needs its real hostname
  (a `staging` record, or a line `152.89.79.68 staging.cavecad.com` in `/etc/hosts` for a test before DNS).
- Mail settings in the email (`mail.cavecad.com`) are not used: sign-in codes go out through the Apps Script mailer.
  Leave the MX and mail TXT records as they are.
- First payment $0; the $15 a month starts Dec 29, 2026. Cancel before then if the host does not fit.

Read from cPanel on 2026-11-29 (nothing was changed there):

- **Setup Node.js App is there**, no apps yet; the create form offers **Node 26.13.1** (we need 22.13 or newer).
- **SSH Access** page exists (key management); whether the shell is switched on for the account is Pinwheel's setting.
- **Cron Jobs** is there. **Subdomains: unlimited.** Limits: 5 GB disk, 2 GB memory, 100% CPU, 25 entry processes, 100
  processes, 488 GB a month of bandwidth. Plenty for a database, scans and a few users.
- **AutoSSL is on** but fails for cavecad.com today, because the name still resolves to the current server
  (23.112.227.12), not this host. For a new name it will pass once the record points here and is **DNS only (grey)**:
  with the Cloudflare proxy on, AutoSSL's HTTP check follows Cloudflare's http-to-https redirect and fails.
  So: staging record grey until the certificate shows, then proxy later if wanted, with Full (strict).
- Shared IP: `152.89.79.68` (shared with other accounts; the app is reached by hostname).

Staging deployed 2026-11-30 (`staging.cavecad.com`, app root `~/cavecad-staging`): DNS-only A record, AutoSSL issued, `/healthz` ok,
`deploy/check-edge.sh` all ok, outbound HTTPS to script.google.com works (302). **SSH is on port 722** (not 22), key login only
(no passphrase deploy key; ssh alias `pinwheel`). Cloudflare today: `cavecad.com`, `api`, `www`, `auth` are DNS-only CNAMEs to
`auth.schonegg.stream`; mail records (MX/SPF/DKIM/DMARC) must stay. Staging has no MAILER_URL/KEY and a new pass key.

Left unchecked from the list below: outbound HTTPS to script.google.com (needs SSH to test), and whether one Node app
can serve two domains.

Original list (what decides whether the host works): **Setup Node.js App** and
its Node versions (22.13 or newer), SSH, Cron Jobs, AutoSSL, CPU/memory/disk limits, outbound HTTPS to
script.google.com, and whether one Node app can serve two domains.

## Decide: proxied (orange) or DNS only (grey)

| | Proxied | DNS only |
|---|---|---|
| Origin address | hidden | public |
| TLS the visitor sees | Cloudflare's | the host's AutoSSL |
| Host certificate | needs one Cloudflare accepts (see below) | AutoSSL just works |
| Redirect rules / caching / WAF | available | not |
| Desktop app POSTs | can be challenged by bot rules | never |
| Visitor address the app sees | the Cloudflare edge (header carries the real one) | the real one |

Recommendation: **proxied**, Full (strict), for the redirects and the hidden origin, with the three cautions
below. If any of them proves awkward, DNS only is a safe fallback for `api.cavecad.com` alone.

Proxied cautions:

- **Origin certificate.** AutoSSL's HTTP check can fail behind the proxy. Either install a free *Cloudflare
  Origin CA* certificate in cPanel (SSL/TLS > Install an SSL certificate) and set Full (strict), or keep the
  record grey until AutoSSL has issued, then turn the cloud on.
- **Real visitor address.** Sign-in limits read it. With the proxy on, set `CLIENT_IP_HEADER=cf-connecting-ip`
  in the host's `.env` (Cloudflare writes that header itself). It can be forged by anyone who reaches the host
  directly, so if cPanel's `.htaccess` allows it, accept web traffic from Cloudflare's published ranges only
  (https://www.cloudflare.com/ips/).
- **Bot Fight Mode** (free plan) cannot be skipped per path. The desktop app's API calls are not browsers and may
  be challenged. Leave it off for this zone, or test the desktop sign-in with it on before relying on it.

## Cloudflare settings for the zone

- SSL/TLS: **Full (strict)**; Edge Certificates: **Always Use HTTPS** on; leave HSTS off until everything works,
  then add it (the session cookie is `__Host-`, which already needs https).
- Speed: **Rocket Loader off, Auto Minify off** (the app ships its own scripts).
- Caching: nothing under `/api/*`, `/signin*`, `/auth/*`, `/downloads/*`, `/healthz` may be cached. A Cache Rule
  "Bypass cache" for those paths. Hashed files under `/assets/` may be cached (the app sets immutable headers).
- Network: WebSockets on (default). Room live updates use **polling** on the shared host (`STREAM_MODE=poll`), so
  no long-held connection crosses Cloudflare (its proxied request limit is about 100 s).
- Upload size: scans go up to 25 MB; the free plan allows 100 MB per request, so no change.

Redirect Rules (Rules > Redirect Rules), each needs a proxied DNS record to exist for the name (an `A` record to
`192.0.2.1` is the usual placeholder when nothing is behind it):

1. `www.cavecad.com` to `https://cavecad.com` + the same path and query, 301.
2. `auth.cavecad.com` to `https://cavecad.com/signin`, 302.
3. If `schonegg.stream` is here: `cave.schonegg.stream` to `https://cavecad.com` + path and query, 301;
   `cave-api.schonegg.stream` to `https://api.cavecad.com` + path and query, **308**.

## Cutover order

Nothing here changes the live site until step 6.

1. **A day ahead:** lower the TTL on `cavecad.com` and `api` records to 1 minute (proxied records are already
   "Auto"; for grey ones set it), so a rollback is quick.
2. **Staging first:** add `staging.cavecad.com` pointing at the host (own app, own database, its own pass key).
   Run the whole check: sign-in code by email, Google sign-in (the redirect URI list in Google's console needs
   the staging address), a scan upload, two devices on one cave, the desktop app's update check.
3. Run `bash deploy/check-edge.sh https://staging.cavecad.com https://staging-api.cavecad.com` (or the host's
   temporary URL before DNS).
4. **Real visitor address check** (README step 7) from two networks, with `CLIENT_IP_HEADER` as chosen above.
5. **Move the data** (README "Moving the data"): stop `cavecad-server` on CT 209, copy a fresh database, the
   `pass-key.json` (same key), `scans/`, `captures/`.
6. **Switch** `cavecad.com` and `api.cavecad.com` to the host, the same minute, then the redirect rules.
7. Verify: `curl https://cavecad.com/healthz`, `deploy/check-edge.sh`, sign in on the phone, open a cave, update
   check from an installed desktop app (it must reach `https://api.cavecad.com/api/desktop-update/...`).
8. Keep the edge VM and CT 209 **stopped but intact** for a week. Rollback is putting the old records back, but
   after step 5 any edit made on the host is not on the old server: roll back only within minutes, or copy the
   data back first.

## What does not change

GitHub secrets and variables (`ACCOUNT_BASE`, `SIGNIN_URL`, `PASS_PUBLIC_KEY`) because the hostnames stay; the
Apps Script mailer; the desktop installers on the GitHub release; the apps already installed (they use
`api.cavecad.com`, which must keep answering as the real app).

## Questions for Nathan

- What do the current DNS records and proxy settings look like (the "Check first" list)?
- Is `schonegg.stream` on the same Cloudflare account?
- Proxied or DNS only for `api.`?
- Does Pinwheel allow `.htaccess` rules (to limit the host to Cloudflare's addresses) and a second domain on one
  Node app (for `api.`)? If not, `api.` needs its own app (README step 2).
