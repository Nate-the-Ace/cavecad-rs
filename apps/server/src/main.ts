// Starts the CaveCAD server: sign-in, the web app, downloads and the account API on one port. Settings come
// from the environment (see .env.example); nothing secret is in the code.
import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import { createPrivateKey } from 'node:crypto';
import { dirname, join, resolve } from 'node:path';
import { openDb } from './db.ts';
import { handleApi, serveApp } from './api.ts';
import { makeWhoIs } from './identity.ts';
import { handleSignin } from './signin.ts';
import { handleDownloads } from './downloads.ts';
import { mayGetIn } from './members.ts';
import { sendCode } from './mailer.ts';
import { streamMode } from './rooms-api.ts';
import { ipSource } from './signin.ts';

// Shared hosting has no EnvironmentFile: settings come from a .env file beside the app (ENV_FILE names another),
// and anything already in the environment (a host's control panel) wins over the file.
try {
  process.loadEnvFile(process.env.ENV_FILE ?? '.env');
} catch (e) {
  if ((e as NodeJS.ErrnoException).code !== 'ENOENT') throw e;
}
const env = process.env;
// STREAM_MODE=poll: no long-lived responses (see rooms-api.ts). CLIENT_IP_HEADER: where the visitor's address is
// read for the sign-in limits (see signin.ts clientIp).
streamMode.poll = env.STREAM_MODE === 'poll';
if (env.CLIENT_IP_HEADER) ipSource.header = env.CLIENT_IP_HEADER.toLowerCase();
const need = (k: string) => env[k] || (() => { throw new Error(`${k} is not set`); })();

const publicUrl = need('PUBLIC_URL');
// Signs the emailed codes and Google's sign-in state: a short one could be guessed.
const codeSecret = need('CODE_SECRET');
if (codeSecret.length < 32) throw new Error('CODE_SECRET must be at least 32 characters (make one: node -e "console.log(require(\'crypto\').randomBytes(32).toString(\'hex\'))")');
const devIdentity = env.DEV_IDENTITY || undefined;
if (devIdentity) {
  // DEV_IDENTITY signs in everyone on this machine, so it must never run on a public address.
  const host = (() => { try { return new URL(publicUrl).hostname; } catch { return ''; } })();
  if (host !== 'localhost' && host !== '127.0.0.1') throw new Error(`DEV_IDENTITY needs a localhost PUBLIC_URL, not ${publicUrl}`);
}
// TAILNET_IDENTITY=1: reached only through `tailscale serve` on this machine. The server must then listen on
// 127.0.0.1, or anyone who can reach the port could claim any email.
const tailnet = env.TAILNET_IDENTITY === '1';
if (tailnet) {
  if (devIdentity) throw new Error('DEV_IDENTITY and TAILNET_IDENTITY cannot run together');
  if (env.HOST !== '127.0.0.1') throw new Error('TAILNET_IDENTITY needs HOST=127.0.0.1');
}

const db = openDb(env.DB_PATH ?? 'cavecad.sqlite');
const passKeyFile = need('PASS_KEY_FILE');
const passKey = (() => {
  let text: string;
  try {
    text = readFileSync(passKeyFile, 'utf8');
  } catch {
    // a new install has none: say what to do, not a bare ENOENT in a host's error log
    throw new Error(
      `No pass key at ${passKeyFile}. Moving a server: copy the old pass-key.json there (everyone's passes stay valid). ` +
        `A new install: node make-pass-key.mjs ${passKeyFile} (it prints VITE_PASS_PUBLIC_KEY for the web build).`,
    );
  }
  return createPrivateKey({ key: JSON.parse(text), format: 'jwk' });
})();
const adminEmail = need('ADMIN_EMAIL');
const mailer = { url: env.MAILER_URL ?? '', key: env.MAILER_KEY ?? '' };
if (!mailer.url || !mailer.key) console.warn('WARNING: MAILER_URL/MAILER_KEY not set — emailed sign-in codes will never be sent');
const feedback = { endpoint: env.FEEDBACK_ENDPOINT ?? '', key: env.FEEDBACK_KEY ?? '' };
if (!feedback.endpoint || !feedback.key) console.warn('WARNING: FEEDBACK_ENDPOINT/FEEDBACK_KEY not set — feedback reports cannot be sent');
const secure = publicUrl.startsWith('https:');
const whoIs = makeWhoIs({ db, tailnet, devIdentity, secure });
const deps = {
  db, passKey, adminEmail, publicUrl, mailer, feedback, tailnet, whoIs,
  scansDir: resolve(env.SCANS_DIR ?? join(dirname(resolve(env.DB_PATH ?? 'cavecad.sqlite')), 'scans')),
  // CaveCAD Capture's old LiDAR shots (retired): kept, and swept when their cave is deleted
  capturesDir: resolve(env.CAPTURES_DIR ?? join(dirname(resolve(env.DB_PATH ?? 'cavecad.sqlite')), 'captures')),
  // the admins' Storage view: the data folder (database, scans, old LiDAR captures, backups), the web app and the downloads
  // lists; STORAGE_LIMIT_MB is the hosting plan's disk (e.g. 5120 on a 5 GB plan)
  storagePaths: [
    dirname(resolve(env.DB_PATH ?? 'cavecad.sqlite')),
    resolve(env.DIST_DIR ?? '../web/dist'),
    ...(env.DOWNLOADS_DIR ? [resolve(env.DOWNLOADS_DIR)] : []),
  ].filter((p, i, all) => !all.some((q, j) => j !== i && p.startsWith(q + '/'))),
  storageLimit: Number(env.STORAGE_LIMIT_MB) > 0 ? Number(env.STORAGE_LIMIT_MB) * 1024 * 1024 : null,
};
const signin = {
  db, publicUrl, secure,
  codes: { db, secret: codeSecret, send: (to: string, code: string) => sendCode(mailer, { to, code }), mayGetIn: (e: string) => mayGetIn(db, e, { adminEmail, now: Date.now() }) },
  google: env.GOOGLE_CLIENT_ID ? { clientId: env.GOOGLE_CLIENT_ID, clientSecret: need('GOOGLE_CLIENT_SECRET'), redirectUri: publicUrl.replace(/\/$/, '') + '/auth/google/callback', stateSecret: codeSecret } : null,
};
const downloads = { db, whoIs, adminEmail, dir: env.DOWNLOADS_DIR ?? '' };
const dist = resolve(env.DIST_DIR ?? '../web/dist');

// Under Phusion Passenger (cPanel/Plesk "Setup Node.js App") the host picks the socket and overrides what is listened on.
const underPassenger = Boolean(env.PASSENGER_APP_ENV || env.IN_PASSENGER);
const server = createServer((req, res) => {
  const path = (req.url ?? '/').split('?')[0];
  if (path === '/healthz') return void res.writeHead(200, { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' }).end(JSON.stringify({ ok: true, node: process.version, streams: streamMode.poll ? 'poll' : 'live' }));
  const p = (async () => {
    if (path === '/signin' || path.startsWith('/signin/') || path.startsWith('/auth/') || path === '/signout') {
      if (await handleSignin(signin, req, res)) return;
    }
    if (path.startsWith('/downloads/') || path === '/api/downloads' || path.startsWith('/api/desktop-update/')) return handleDownloads(downloads, req, res);
    if (path.startsWith('/api/')) return handleApi(deps, req, res);
    return serveApp(deps, dist, req, res);
  })();
  p.catch((e) => {
    console.error(e);
    if (res.headersSent) res.destroy();
    else res.writeHead(500, { 'Content-Type': 'application/json' }).end('{"error":"server"}');
  });
});
if (underPassenger) server.listen(Number(env.PORT ?? 0), () => console.log('CaveCAD server under Passenger'));
else server.listen(Number(env.PORT ?? 8787), env.HOST ?? '0.0.0.0', () => console.log(`CaveCAD server on ${env.HOST ?? '0.0.0.0'}:${env.PORT ?? 8787}`));
