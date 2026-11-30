import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createServer, type Server } from 'node:http';
import { generateKeyPairSync } from 'node:crypto';
import { readdirSync, readFileSync, statSync, existsSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { openDb } from '../src/db.ts';
import { handleApi, type ApiDeps } from '../src/api.ts';
import { makeFeedbackLimiter } from '../src/feedback.ts';

const HOUR = 3_600_000;

test('limiter: 10 per hour per address, then the hour slides', () => {
  let t = 1_000_000;
  const lim = makeFeedbackLimiter(() => t);
  for (let i = 0; i < 10; i++) assert.equal(lim.take('1.1.1.1'), true);
  assert.equal(lim.take('1.1.1.1'), false);
  assert.equal(lim.take('2.2.2.2'), true, 'another address is not affected');
  t += HOUR + 1;
  assert.equal(lim.take('1.1.1.1'), true);
});

test('limiter: 200 per hour across all addresses; a refused one is not counted', () => {
  let t = 5_000_000;
  const lim = makeFeedbackLimiter(() => t);
  for (let i = 0; i < 200; i++) assert.equal(lim.take(`10.0.${i >> 8}.${i % 256}`), true);
  assert.equal(lim.take('9.9.9.9'), false);
  t += HOUR + 1;
  assert.equal(lim.take('9.9.9.9'), true);
});

const ENDPOINT = 'https://script.example/exec';
const KEY = 'sekret/key&1';

async function start(extra: Partial<ApiDeps> = {}) {
  const calls: { url: string; init: RequestInit }[] = [];
  let reply: () => Promise<unknown> = async () => ({ json: async () => ({ ok: true }) });
  const deps: ApiDeps = {
    db: openDb(':memory:'), adminEmail: 'a@example.com', passKey: generateKeyPairSync('ed25519').privateKey, publicUrl: 'https://cave.test',
    mailer: { url: '', key: '' }, whoIs: async () => null,
    feedback: { endpoint: ENDPOINT, key: KEY, fetch: (async (url: string, init: RequestInit) => { calls.push({ url, init }); return reply(); }) as unknown as typeof fetch },
    ...extra,
  };
  const server: Server = createServer((req, res) => void handleApi(deps, req, res));
  await new Promise<void>((r) => server.listen(0, '127.0.0.1', r));
  const base = `http://127.0.0.1:${(server.address() as { port: number }).port}`;
  const post = async (body: Uint8Array | string, headers: Record<string, string> = { 'content-type': 'application/zip' }, path = '/api/feedback?name=r.zip') => {
    const res = await fetch(base + path, { method: 'POST', headers, body: body as BodyInit });
    const text = await res.text();
    return { status: res.status, text, json: text.startsWith('{') ? JSON.parse(text) : null };
  };
  return { server, post, calls, setReply: (f: () => Promise<unknown>) => (reply = f) };
}

test('forwards the zip as base64 text with the key, answers ok; neither endpoint nor key is ever in an answer', async () => {
  const { server, post, calls } = await start();
  try {
    const bytes = Uint8Array.from([80, 75, 3, 4, 1, 2, 3, 250]);
    const r = await post(bytes);
    assert.equal(r.status, 200);
    assert.deepEqual(r.json, { ok: true });
    assert.equal(calls.length, 1);
    assert.equal(calls[0].url, `${ENDPOINT}?k=${encodeURIComponent(KEY)}`);
    assert.equal(calls[0].init.method, 'POST');
    assert.equal((calls[0].init.headers as Record<string, string>)['content-type'], 'text/plain;charset=utf-8');
    assert.equal(calls[0].init.body, Buffer.from(bytes).toString('base64'));
    assert.ok(!r.text.includes('sekret') && !r.text.includes('script.example'));
  } finally { server.close(); }
});

test('octet-stream is accepted too; other types are refused', async () => {
  const { server, post } = await start();
  try {
    assert.equal((await post('PK', { 'content-type': 'application/octet-stream' })).status, 200);
    assert.equal((await post('PK', { 'content-type': 'text/plain' })).status, 415);
  } finally { server.close(); }
});

test('relay errors pass through with status 200; an unreachable or non-JSON relay is 502', async () => {
  const { server, post, setReply } = await start();
  try {
    for (const error of ['key', 'too-big', 'busy', 'bad-zip', 'no-report']) {
      setReply(async () => ({ json: async () => ({ ok: false, error }) }));
      const r = await post('PK');
      assert.equal(r.status, 200);
      assert.deepEqual(r.json, { ok: false, error });
    }
    setReply(async () => { throw new Error('connect ECONNREFUSED https://script.example/exec?k=sekret'); });
    let r = await post('PK');
    assert.equal(r.status, 502);
    assert.deepEqual(r.json, { ok: false, error: 'relay' });
    setReply(async () => ({ json: async () => { throw new SyntaxError('html'); } }));
    r = await post('PK');
    assert.equal(r.status, 502);
    assert.ok(!r.text.includes('sekret'));
  } finally { server.close(); }
});

test('not configured: 503', async () => {
  const { server, post, calls } = await start({ feedback: { endpoint: '', key: '' } });
  try {
    const r = await post('PK');
    assert.equal(r.status, 503);
    assert.deepEqual(r.json, { ok: false, error: 'not-configured' });
    assert.equal(calls.length, 0);
  } finally { server.close(); }
});

test('a body over 10 MB is refused 413 and never forwarded', async () => {
  const { server, post, calls } = await start();
  try {
    const r = await post(new Uint8Array(10 * 1024 * 1024 + 1));
    assert.equal(r.status, 413);
    assert.deepEqual(r.json, { error: 'too-big' });
    assert.equal(calls.length, 0);
    assert.equal((await post(new Uint8Array(1024 * 1024))).status, 200);
  } finally { server.close(); }
});

test('over the per-address limit answers busy without forwarding', async () => {
  const { server, post, calls } = await start();
  try {
    for (let i = 0; i < 10; i++) assert.deepEqual((await post('PK')).json, { ok: true });
    const r = await post('PK');
    assert.equal(r.status, 200);
    assert.deepEqual(r.json, { ok: false, error: 'busy' });
    assert.equal(calls.length, 10);
  } finally { server.close(); }
});

test('cross-site is refused; the desktop origin may post without a bearer', async () => {
  const { server, post, calls } = await start();
  try {
    assert.equal((await post('PK', { 'content-type': 'application/zip', 'sec-fetch-site': 'cross-site' })).status, 403);
    assert.equal((await post('PK', { 'content-type': 'application/zip', origin: 'https://evil.example' })).status, 403);
    assert.equal(calls.length, 0);
    const d = await post('PK', { 'content-type': 'application/zip', origin: 'tauri://localhost', 'sec-fetch-site': 'cross-site' });
    assert.equal(d.status, 200);
    // zip is not allowed on other paths
    assert.equal((await post('PK', { 'content-type': 'application/zip' }, '/api/invite-requests')).status, 415);
  } finally { server.close(); }
});

test('no web source or workflow carries VITE_FEEDBACK (the relay key must never be in a build)', () => {
  const root = resolve(import.meta.dirname, '..', '..', '..');
  const hits: string[] = [];
  const walk = (p: string) => {
    if (!existsSync(p)) return;
    if (statSync(p).isDirectory()) {
      for (const n of readdirSync(p)) if (n !== 'node_modules' && n !== 'dist') walk(join(p, n));
    } else if (readFileSync(p).includes('VITE_FEEDBACK')) hits.push(p.slice(root.length + 1));
  };
  for (const p of ['apps/web/src', 'apps/web/vite.config.ts', '.github/workflows']) walk(join(root, p));
  assert.deepEqual(hits, []);
});
