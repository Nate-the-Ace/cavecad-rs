import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash, generateKeyPairSync } from 'node:crypto';
import { createServer } from 'node:http';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { openDb } from '../src/db.ts';
import { handleApi, type ApiDeps } from '../src/api.ts';
import { handleSignin, type SigninDeps } from '../src/signin.ts';
import { googleStart, googleFinish, validDesktop } from '../src/google.ts';
import { createHandoff, redeemHandoff } from '../src/handoff.ts';
import { makeWhoIs } from '../src/identity.ts';
import { createSession, revokeAllFor } from '../src/sessions.ts';
import { createStudioSession, findStudioSession, studioMay } from '../src/studio.ts';

const OWNER = 'owner@example.com';
const CAVE = 'cave-0123456789';
const verifier = 'v'.repeat(43);
const challenge = createHash('sha256').update(verifier).digest('base64url');
const who = (email: string) => ({ email, name: 'N', provider: 'email' as const, subject: 'session' });

/** The real identity check (not a stand-in), so what a CaveStudio token opens is what it would open live. */
async function start() {
  const db = openDb(':memory:');
  const sent: string[] = [];
  const publicUrl = 'https://cavecad.test';
  const api: ApiDeps = { db, adminEmail: OWNER, passKey: generateKeyPairSync('ed25519').privateKey, publicUrl, mailer: { url: '', key: '' }, whoIs: makeWhoIs({ db }), scansDir: mkdtempSync(join(tmpdir(), 'scans-')) };
  const signin: SigninDeps = { db, publicUrl, secure: true, google: null, codes: { db, secret: 'secret-0123456789abcdef', send: async (_, code) => (sent.push(code), true), mayGetIn: () => true } };
  const server = createServer((req, res) => void ((req.url ?? '').startsWith('/api/') ? handleApi(api, req, res) : handleSignin(signin, req, res)));
  await new Promise<void>((r) => server.listen(0, '127.0.0.1', r));
  const base = `http://127.0.0.1:${(server.address() as { port: number }).port}`;
  const call = async (token: string | null, method: string, path: string, body?: object, extra: Record<string, string> = {}) => {
    const res = await fetch(base + path, { method, headers: { 'Content-Type': 'application/json', ...(token ? { Authorization: `Bearer ${token}` } : {}), ...extra }, body: body && JSON.stringify(body) });
    return { status: res.status, json: (await res.json().catch(() => null)) as any };
  };
  // the owner, in CaveCAD, with one open cave
  const cad = createSession(db, who(OWNER), 'desktop', Date.now());
  const device = (await call(cad, 'POST', '/api/devices', { publicKey: 'A'.repeat(43) })).json.device.id;
  const h = { 'X-Cave-Device': device };
  assert.equal((await call(cad, 'POST', '/api/caves', { id: CAVE, storage: 'open' }, h)).status, 200);
  assert.equal((await call(cad, 'PUT', `/api/caves/${CAVE}/snapshot`, { upTo: 0, version: 0, locked: '{"upTo":0,"ops":"[]"}' }, h)).status, 200);
  return { db, sent, server, base, call, cad, h };
}

test('signing in from CaveStudio: its own link, its own token, once', async () => {
  const { sent, server, base, call } = await start();
  try {
    const page = await (await fetch(`${base}/signin?desktop=studio&challenge=${challenge}&state=st`)).text();
    assert.ok(page.includes('You can go back to CaveStudio now.'));
    await call(null, 'POST', '/signin/code', { email: OWNER });
    await new Promise((r) => setImmediate(r));
    const next = new URL((await call(null, 'POST', '/signin/verify', { email: OWNER, code: sent[0], desktop: 'studio', challenge, state: 'st' })).json.next);
    assert.equal(next.protocol + '//' + next.host, 'cavestudio://auth');
    assert.equal(next.searchParams.get('state'), 'st');
    const code = next.searchParams.get('code')!;
    assert.equal((await call(null, 'POST', '/api/desktop-token', { code, verifier })).status, 400, 'never a full CaveCAD session');
    const got = await call(null, 'POST', '/api/studio-token', { code, verifier });
    assert.equal(got.status, 200);
    assert.equal((await call(got.json.token, 'GET', '/api/caves')).json.caves[0].id, CAVE);
    assert.equal((await call(null, 'POST', '/api/studio-token', { code, verifier })).status, 400, 'once');
    const done = await (await fetch(`${base}/signin?done=desktop&next=${encodeURIComponent(next.href)}`)).text();
    assert.ok(done.includes('Open CaveStudio') && done.includes('cavestudio:'));
    const bad = await (await fetch(`${base}/signin?done=desktop&next=${encodeURIComponent('cavestudiox://auth?code=a')}`)).text();
    assert.ok(!bad.includes('cavestudiox'));
  } finally {
    server.close();
  }
});

test('a CaveCAD hand-off is not a CaveStudio one', () => {
  const db = openDb(':memory:');
  const now = Date.now();
  assert.equal(redeemHandoff(db, createHandoff(db, who(OWNER), challenge, now), verifier, now, 'cavestudio'), null);
});

test('CaveStudio reads a cave and can change nothing', async () => {
  const { db, server, call, cad, h } = await start();
  try {
    const token = createStudioSession(db, who(OWNER), Date.now());
    const c = `/api/caves/${CAVE}`;
    const before = JSON.stringify((await call(cad, 'GET', '/api/caves', undefined, h)).json);
    assert.equal((await call(token, 'GET', `${c}/snapshot`)).json.snapshot.upTo, 0);
    assert.equal((await call(token, 'GET', `${c}/scans`)).status, 200);
    const id = '00000000-0000-4000-8000-000000000000';
    // every route that changes something, asked by the cave's own owner; with and without a device
    const writes: [string, string][] = [
      ['POST', '/api/caves'], ['DELETE', c], ['POST', `${c}/leave`], ['POST', `${c}/entries`], ['PUT', `${c}/snapshot`], ['PUT', `${c}/label`],
      ['POST', `${c}/open`], ['POST', `${c}/keys`], ['POST', `${c}/presence`], ['PUT', `${c}/scans`], ['DELETE', `${c}/scans`], ['POST', `${c}/rooms`],
      ['PATCH', `${c}/rooms/${id}`], ['DELETE', `${c}/rooms/${id}`], ['PUT', `${c}/rooms/${id}/guests/${id}`], ['DELETE', `${c}/rooms/${id}/guests/${id}`],
      ['POST', `${c}/rooms/${id}/invited`], ['DELETE', `${c}/rooms/${id}/invited`], ['POST', `${c}/rooms/${id}/notes`], ['DELETE', `${c}/rooms/${id}/notes/1`],
      ['POST', '/api/devices'], ['PATCH', '/api/me'], ['PUT', '/api/me/prefs/theme'], ['POST', '/api/patterns'], ['POST', '/api/me/drives'],
      ['POST', '/api/admin/invites'], ['PUT', '/api/admin/settings/signups'], ['DELETE', `/api/admin/members/${id}`],
    ];
    for (const [method, path] of writes)
      for (const extra of [{}, h]) {
        const r = await call(token, method, path, { version: 0, locked: '{}' }, extra as Record<string, string>);
        assert.deepEqual([r.status, r.json], [403, { error: 'read-only' }], `${method} ${path}`);
      }
    // and what it has no need to read
    for (const path of ['/api/me', '/api/devices', '/api/admin/members', '/api/members/directory', `${c}/rooms`, `${c}/notes`, `${c}/missing`]) assert.equal((await call(token, 'GET', path)).status, 403, path);
    assert.equal(JSON.stringify((await call(cad, 'GET', '/api/caves', undefined, h)).json), before);
    assert.equal(await makeWhoIs({ db })({ socket: {}, headers: { authorization: `Bearer ${token}` } }), null, 'no other part of the server knows this token');
  } finally {
    server.close();
  }
});

test('CaveStudio learns whose session it is, and nothing more', async () => {
  const { db, server, call, cad } = await start();
  try {
    const picture = 'data:image/jpeg;base64,AAAA';
    await call(cad, 'PATCH', '/api/me', { displayName: 'Pat Reed', colour: '#8e6cef', avatar: picture });
    const token = createStudioSession(db, who(OWNER), Date.now());
    assert.deepEqual((await call(token, 'GET', '/api/studio-me')).json, { name: 'Pat Reed', email: OWNER, colour: '#8e6cef', avatar: picture });
    assert.equal((await call(token, 'PATCH', '/api/studio-me', { displayName: 'X' })).status, 403);
    assert.equal((await call(null, 'GET', '/api/studio-me')).status, 401);
    assert.equal((await call(createStudioSession(db, who('nobody@example.com'), Date.now()), 'GET', '/api/studio-me')).status, 403);
  } finally {
    server.close();
  }
});

test('only GET is ever allowed', () => {
  for (const m of ['POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'get']) assert.equal(studioMay(m, '/api/caves'), false);
  assert.equal(studioMay('GET', `/api/caves/${CAVE}/stream/../entries`), false);
});

test('sees only caves shared with them; not a member, signed out, removed or expired gets nothing', async () => {
  const { db, server, call } = await start();
  try {
    const now = Date.now();
    const outsider = createStudioSession(db, who('nobody@example.com'), now);
    assert.deepEqual([(await call(outsider, 'GET', '/api/caves')).status, (await call(outsider, 'GET', '/api/caves')).json], [403, { error: 'not-invited' }]);
    db.prepare("UPDATE settings SET value = 'open' WHERE key = 'signups'").run();
    assert.deepEqual((await call(outsider, 'GET', '/api/caves')).json.caves, []);
    assert.ok([403, 404].includes((await call(outsider, 'GET', `/api/caves/${CAVE}/snapshot`)).status));
    assert.ok([403, 404].includes((await call(outsider, 'GET', `/api/caves/${CAVE}/stream`)).status));
    const a = createStudioSession(db, who(OWNER), now);
    const b = createStudioSession(db, who(OWNER), now);
    assert.equal((await call(a, 'POST', '/api/studio-signout')).status, 200);
    assert.equal((await call(a, 'GET', '/api/caves')).status, 401);
    assert.equal((await call(b, 'GET', '/api/caves')).status, 200, 'only the one signed out');
    assert.equal(findStudioSession(db, b, now + 31 * 86_400_000), null);
    revokeAllFor(db, OWNER, now);
    assert.equal((await call(b, 'GET', '/api/caves')).status, 401);
  } finally {
    server.close();
  }
});

test('Google keeps which app asked', async () => {
  const c = { clientId: 'c', clientSecret: 's', redirectUri: 'https://cavecad.test/cb', stateSecret: 'k' };
  const desktop = validDesktop({ desktop: 'studio', challenge, state: 'st' });
  assert.deepEqual(desktop, { challenge, state: 'st', studio: true });
  const s = googleStart(c, { returnTo: '/', desktop }, 0);
  const q = new URLSearchParams({ error: 'access_denied', state: new URL(s.location).searchParams.get('state')! });
  assert.deepEqual((await googleFinish(c, q, s.cookie.split(';')[0], 0)).desktop, desktop);
});

test('a database from before gains the app column', () => {
  const file = join(mkdtempSync(join(tmpdir(), 'db-')), 'old.sqlite');
  const old = openDb(file);
  old.exec('ALTER TABLE handoffs DROP COLUMN app; DROP TABLE studio_sessions');
  old.close();
  const db = openDb(file);
  const now = Date.now();
  assert.ok(redeemHandoff(db, createHandoff(db, who(OWNER), challenge, now, 'cavestudio'), verifier, now, 'cavestudio'));
  assert.ok(createStudioSession(db, who(OWNER), now));
});
