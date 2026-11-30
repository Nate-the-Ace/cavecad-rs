import { test } from 'node:test';
import assert from 'node:assert/strict';
import { openDb } from '../src/db.ts';
import * as M from '../src/members.ts';
import { submitRequest, listRequests, dismissRequest, approveRequest, dismissAll, ipKey } from '../src/requests.ts';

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

test('ipKey: IPv4 as is, IPv6 by its /48, IPv4-mapped IPv6 as the IPv4, unknown formats untouched', () => {
  assert.equal(ipKey('203.0.113.7'), '203.0.113.7');
  assert.equal(ipKey('2001:db8:aaaa:1:2:3:4:5'), '2001:db8:aaaa::/48');
  assert.equal(ipKey('2001:db8:aaaa:ffff::1'), '2001:db8:aaaa::/48');
  assert.equal(ipKey('2001:db8:aaaa:1::/64'), '2001:db8:aaaa::/48'); // what signin.ts clientIp hands over
  assert.equal(ipKey('::ffff:203.0.113.7'), '203.0.113.7');
  assert.equal(ipKey('whatever'), 'whatever');
  assert.equal(ipKey(''), '');
});

test('addresses in one IPv6 /48 share the per-IP cap', () => {
  const { db } = setup();
  for (let i = 0; i < 8; i++) submitRequest(db, `v${i}@x.co`, '', `2001:db8:aaaa:${i}::/64`, NOW + i);
  assert.equal(listRequests(db).length, 5);
});

test('at most 60 requests are stored an hour overall', () => {
  const { db } = setup();
  for (let i = 0; i < 80; i++) submitRequest(db, `g${i}@x.co`, '', `10.0.${i}.1`, NOW + i);
  assert.equal(listRequests(db).length, 60);
  submitRequest(db, 'later@x.co', '', '10.9.9.9', NOW + 3_700_000);
  assert.equal(listRequests(db).length, 61);
});

test('approved and dismissed requests older than 30 days are pruned on submit', () => {
  const { db, adminId } = setup();
  submitRequest(db, 'old@x.co', '', '1.1.1.1', NOW);
  submitRequest(db, 'pend@x.co', '', '1.1.1.2', NOW);
  // both rows share a timestamp, so pick the one to dismiss by address, not by list position (ids are random)
  dismissRequest(db, adminId, listRequests(db).find((r) => r.email === 'old@x.co')!.id);
  const DAY = 86_400_000;
  submitRequest(db, 'new@x.co', '', '1.1.1.3', NOW + 31 * DAY);
  const rows = db.prepare('SELECT email FROM invite_requests ORDER BY email').all() as { email: string }[];
  assert.deepEqual(rows.map((r) => r.email), ['new@x.co', 'pend@x.co']);
});

test('dismissAll closes every pending request, admins only, and counts them', () => {
  const { db, adminId } = setup();
  submitRequest(db, 'a@x.co', '', '1.1.1.1', NOW);
  submitRequest(db, 'b@x.co', '', '1.1.1.2', NOW);
  assert.throws(() => dismissAll(db, 'nobody'), /not-admin/);
  assert.equal(dismissAll(db, adminId), 2);
  assert.equal(listRequests(db).length, 0);
  assert.equal(dismissAll(db, adminId), 0);
});

test('approve keeps the role of a waiting invite for that email', () => {
  const { db, adminId } = setup();
  M.createInvite(db, adminId, 'rick@example.com', 'admin', NOW);
  submitRequest(db, 'rick@example.com', '', '1.1.1.1', NOW + 1);
  const made = approveRequest(db, adminId, listRequests(db)[0].id, NOW + 2);
  assert.equal(made.invite.role, 'admin');
  assert.equal(M.listInvites(db, NOW + 2).length, 1);
});

test('approve for someone who became a member dismisses the request and throws already-member', () => {
  const { db, adminId } = setup();
  submitRequest(db, 'rick@example.com', '', '1.1.1.1', NOW);
  const { token } = M.createInvite(db, adminId, 'rick@example.com', 'member', NOW + 1);
  M.resolve(db, { email: 'rick@example.com', name: 'Rick', provider: null, subject: '' }, { adminEmail: ADMIN, now: NOW + 2, token });
  const id = listRequests(db)[0].id;
  assert.throws(() => approveRequest(db, adminId, id, NOW + 3), /already-member/);
  assert.equal(listRequests(db).length, 0);
});
