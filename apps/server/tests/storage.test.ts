// The admins' Storage view: whose bytes are whose, files counted once, snapshots shared by owners, the remainder.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { openDb } from '../src/db.ts';
import { createInvite, resolve } from '../src/members.ts';
import { createCave, addRoom, setGuest } from '../src/rooms.ts';
import { putScan } from '../src/scans.ts';
import { storageReport, sizeOf } from '../src/storage.ts';

const T = 1_800_000_000_000;
const ADMIN = 'nathan@example.com';
const PNG = (n: number) => Buffer.concat([Buffer.from('89504e470d0a1a0a0000000d49484452', 'hex'), Buffer.alloc(n, 7)]);

function setup() {
  const db = openDb(':memory:');
  const dir = mkdtempSync(join(tmpdir(), 'cave-storage-'));
  let owner = '';
  const join2 = (email: string, name: string) => {
    if (email !== ADMIN) createInvite(db, owner, email, 'member', T);
    const r = resolve(db, { email, name, provider: 'google', subject: email }, { adminEmail: ADMIN, now: T });
    return r.status === 'member' ? r.member.id : '';
  };
  owner = join2(ADMIN, 'Nathan');
  const ana = join2('ana@example.com', 'Ana');
  const ben = join2('ben@example.com', 'Ben');
  createCave(db, owner, 'cave-open1', [], T, 'open');
  createCave(db, owner, 'cave-open2', [], T, 'open');
  db.prepare("INSERT INTO cave_labels (cave_id, key_version, locked, updated_at) VALUES ('cave-open1', 0, ?, ?)").run(JSON.stringify({ name: 'Pitfall Cave' }), T);
  const team = addRoom(db, owner, 'cave-open1', 'Team', T);
  setGuest(db, owner, 'cave-open1', team, ana, 'editor', T);
  return { db, dir, owner, ana, ben, team };
}

const history = (db: ReturnType<typeof openDb>, cave: string, n: number, author: string, bytes: number, room: string) =>
  db.prepare('INSERT INTO history (cave_id, number, key_version, locked, author_member, author_device, room_id, received_at) VALUES (?, ?, 0, ?, ?, ?, ?, ?)').run(cave, n, 'x'.repeat(bytes), author, 'dev', room, T);

test('scans count once for their first uploader; history to its author; snapshot split between owners', () => {
  const { db, dir, owner, ana, ben, team } = setup();
  const page = PNG(984); // 1000 bytes
  putScan(db, dir, owner, 'cave-open1', 'p1.png', page, T);
  putScan(db, dir, ana, 'cave-open1', 'p1-again.png', page, T + 1); // same file: already counted for Nathan
  putScan(db, dir, ana, 'cave-open1', 'p2.png', PNG(484), T + 2); // 500 bytes
  history(db, 'cave-open1', 1, owner, 300, team);
  history(db, 'cave-open1', 2, ana, 200, team);
  history(db, 'cave-open2', 1, owner, 50, team);
  // a second owner on cave-open1: the snapshot is split between them
  db.prepare("INSERT INTO cave_owners (cave_id, member_id) VALUES ('cave-open1', ?)").run(ana);
  db.prepare("INSERT INTO snapshots (cave_id, up_to, key_version, locked, created_at) VALUES ('cave-open1', 2, 0, ?, ?)").run('s'.repeat(400), T);

  const r = storageReport(db);
  const by = Object.fromEntries(r.people.map((p) => [p.name, p]));
  assert.equal(by.Nathan.scans, 1000);
  assert.equal(by.Nathan.scanCount, 1);
  assert.equal(by.Ana.scans, 500, 'the repeated page is not counted again');
  assert.equal(by.Nathan.caveData, 300 + 50 + 200);
  assert.equal(by.Ana.caveData, 200 + 200);
  assert.equal(by.Nathan.edits, 2);
  assert.equal(by.Nathan.total, 1550);
  assert.equal(by.Ben.total, 0);
  assert.deepEqual(r.people.map((p) => p.name), ['Nathan', 'Ana', 'Ben'], 'biggest first');
  assert.deepEqual(by.Nathan.caves.map((c) => [c.name, c.bytes]), [['Pitfall Cave', 1500], [null, 50]], 'caves biggest first, a locked or unnamed one has no name');
  assert.equal(r.limit, null);
  assert.equal(r.measured, 0);
  void ben;
});

test('the remainder of what is measured on disk is the system share; the plan limit passes through', () => {
  const { db } = setup();
  const root = mkdtempSync(join(tmpdir(), 'cave-storage-disk-'));
  mkdirSync(join(root, 'sub'));
  writeFileSync(join(root, 'a.bin'), Buffer.alloc(700));
  writeFileSync(join(root, 'sub', 'b.bin'), Buffer.alloc(300));
  assert.equal(sizeOf(root), 1000);
  assert.equal(sizeOf(join(root, 'missing')), 0);
  const r = storageReport(db, { paths: [root], limit: 5 * 1024 * 1024 * 1024 });
  assert.equal(r.measured, 1000);
  assert.equal(r.system, 1000, 'no one owns anything yet');
  assert.equal(r.limit, 5 * 1024 * 1024 * 1024);
});
