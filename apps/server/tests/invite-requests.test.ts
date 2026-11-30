import { test } from 'node:test';
import assert from 'node:assert/strict';
import { openDb } from '../src/db.ts';
import * as M from '../src/members.ts';
import { submitRequest, listRequests, dismissRequest, approveRequest } from '../src/requests.ts';

const ADMIN = 'nathan@example.com';
const NOW = 1_800_000_000_000;

function setup() {
  const db = openDb(':memory:');
  const r = M.resolve(db, { email: ADMIN, name: 'Nathan', provider: null, subject: '' }, { adminEmail: ADMIN, now: NOW });
  assert.equal(r.status, 'member');
  return { db, adminId: (r as { member: { id: string } }).member.id };
}

test('a valid request is stored once, whatever the case', () => {
  const { db } = setup();
  assert.deepEqual(submitRequest(db, 'Rick@Example.com', 'caver', '1.1.1.1', NOW), { ok: true });
  assert.deepEqual(submitRequest(db, 'rick@example.com', 'again', '1.1.1.1', NOW + 1), { ok: true });
  const all = listRequests(db);
  assert.equal(all.length, 1);
  assert.equal(all[0].email, 'rick@example.com');
  assert.equal(all[0].note, 'caver');
});

test('a bad address is refused; the note is cut to 500 characters', () => {
  const { db } = setup();
  assert.deepEqual(submitRequest(db, 'nope', '', '1.1.1.1', NOW), { ok: false, error: 'bad-email' });
  assert.deepEqual(submitRequest(db, '', '', '1.1.1.1', NOW), { ok: false, error: 'bad-email' });
  submitRequest(db, 'a@b.co', 'x'.repeat(900), '1.1.1.1', NOW);
  assert.equal(listRequests(db)[0].note.length, 500);
});

test('a current member gets the same answer and no row', () => {
  const { db } = setup();
  assert.deepEqual(submitRequest(db, ADMIN, '', '1.1.1.1', NOW), { ok: true });
  assert.equal(listRequests(db).length, 0);
});

test('one IP stores at most 5 an hour; later ones look fine but are dropped', () => {
  const { db } = setup();
  for (let i = 0; i < 8; i++) assert.deepEqual(submitRequest(db, `p${i}@x.co`, '', '9.9.9.9', NOW + i), { ok: true });
  assert.equal(listRequests(db).length, 5);
  assert.deepEqual(submitRequest(db, 'later@x.co', '', '9.9.9.9', NOW + 3_700_000), { ok: true });
  assert.equal(listRequests(db).length, 6);
});

test('approve makes a normal invite and closes the request; dismiss closes it', () => {
  const { db, adminId } = setup();
  submitRequest(db, 'rick@example.com', '', '1.1.1.1', NOW);
  submitRequest(db, 'sam@example.com', '', '2.2.2.2', NOW);
  const [a, b] = listRequests(db);
  const made = approveRequest(db, adminId, a.id, NOW + 5);
  assert.equal(made.invite.email, a.email);
  assert.ok(made.token.length > 20);
  dismissRequest(db, adminId, b.id);
  assert.equal(listRequests(db).length, 0);
  assert.equal(M.listInvites(db, NOW + 5).length, 1);
});

test('only an admin approves or dismisses; an unknown id is refused', () => {
  const { db, adminId } = setup();
  submitRequest(db, 'rick@example.com', '', '1.1.1.1', NOW);
  const [r] = listRequests(db);
  assert.throws(() => approveRequest(db, 'not-an-admin', r.id, NOW), /not-admin/);
  assert.throws(() => dismissRequest(db, 'not-an-admin', r.id), /not-admin/);
  assert.throws(() => approveRequest(db, adminId, 'missing', NOW), /not-found/);
});
