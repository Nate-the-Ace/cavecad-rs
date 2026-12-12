// CaveCAD Capture's old LiDAR shots (retired): no routes, but a deleted cave still takes its rows and files with it,
// and a file another cave still uses stays.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { generateKeyPairSync } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { openDb, type Db } from '../src/db.ts';
import { handleApi, type ApiDeps } from '../src/api.ts';

const ADMIN = 'nathan@example.com';
const PUB = (n: number) => ('P'.repeat(30) + n).padEnd(43, 'x');
const A = 'a'.repeat(64);
const B = 'b'.repeat(64);
const SHARED = 'c'.repeat(64);

/** A kept shot as the retired captures route left it: a row and a file named by its sha. */
function keep(db: Db, dir: string, cave: string, shot: string, sha: string): void {
  db.prepare(
    `INSERT INTO cave_captures (cave_id, shot_id, sha, size, station_id, station_label, captured_at, device, added_by, added_at)
     VALUES (?, ?, ?, 4, '', 'A1', 1, 'iPhone', 'm', 1)`,
  ).run(cave, shot, sha);
  writeFileSync(join(dir, sha), 'shot');
}

test('deleting a cave removes its old capture rows, files and half-sent parts; a shared file stays', async () => {
  const db = openDb(':memory:');
  const dir = mkdtempSync(join(tmpdir(), 'cave-old-captures-'));
  const deps: ApiDeps = {
    db, adminEmail: ADMIN, passKey: generateKeyPairSync('ed25519').privateKey, publicUrl: 'http://127.0.0.1', mailer: { url: '', key: '' }, capturesDir: dir,
    whoIs: async (r) => { const e = r.headers['x-test-user']; return e ? { email: String(e), name: String(e).split('@')[0], provider: null, subject: '' } : null; },
  };
  const server = createServer((req, res) => void handleApi(deps, req, res));
  await new Promise<void>((r) => server.listen(0, '127.0.0.1', r));
  const base = `http://127.0.0.1:${(server.address() as { port: number }).port}`;
  const h = (device = '') => ({ 'x-test-user': ADMIN, 'Content-Type': 'application/json', ...(device ? { 'X-Cave-Device': device } : {}) });
  try {
    const dev = (await (await fetch(base + '/api/devices', { method: 'POST', headers: h(), body: JSON.stringify({ publicKey: PUB(1) }) })).json()).device.id;
    for (const id of ['cave-open1', 'cave-open2']) {
      assert.equal((await fetch(base + '/api/caves', { method: 'POST', headers: h(dev), body: JSON.stringify({ id, storage: 'open' }) })).status, 200);
    }
    keep(db, dir, 'cave-open1', 'shot-a', A);
    keep(db, dir, 'cave-open1', 'shot-s', SHARED);
    keep(db, dir, 'cave-open2', 'shot-b', B);
    keep(db, dir, 'cave-open2', 'shot-s', SHARED);
    mkdirSync(join(dir, 'uploads'));
    writeFileSync(join(dir, 'uploads', `cave-open1-${'d'.repeat(64)}.part`), 'half');
    writeFileSync(join(dir, 'uploads', `cave-open2-${'e'.repeat(64)}.part`), 'half');
    // the routes are gone
    assert.notEqual((await fetch(base + '/api/caves/cave-open1/captures', { headers: h() })).status, 200);

    assert.equal((await fetch(base + '/api/caves/cave-open1', { method: 'DELETE', headers: h(dev) })).status, 200);
    const rows = (cave: string) => (db.prepare('SELECT COUNT(*) AS n FROM cave_captures WHERE cave_id = ?').get(cave) as { n: number }).n;
    assert.equal(rows('cave-open1'), 0);
    assert.equal(rows('cave-open2'), 2, "the other cave's rows stay");
    assert.ok(!existsSync(join(dir, A)), 'its own file is gone');
    assert.ok(existsSync(join(dir, SHARED)), 'a file another cave uses stays');
    assert.ok(existsSync(join(dir, B)));
    assert.deepEqual(readdirSync(join(dir, 'uploads')), [`cave-open2-${'e'.repeat(64)}.part`]);

    assert.equal((await fetch(base + '/api/caves/cave-open2', { method: 'DELETE', headers: h(dev) })).status, 200);
    assert.equal((db.prepare('SELECT COUNT(*) AS n FROM cave_captures').get() as { n: number }).n, 0);
    assert.deepEqual(readdirSync(dir).filter((n) => n !== 'uploads'), [], 'no capture files left');
    assert.deepEqual(readdirSync(join(dir, 'uploads')), []);
  } finally {
    server.close();
  }
});
