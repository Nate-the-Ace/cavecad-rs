// Invite requests: a person with no account asks to be invited. Anyone may ask; only an admin decides. The reply to
// a valid address is always the same, so the form neither says who is a member nor who has asked already.
import { randomUUID } from 'node:crypto';
import type { Db } from './db.ts';
import { createInvite, isAdmin, listInvites, type Invite } from './members.ts';

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
const NOTE_MAX = 500;
const PER_IP_HOUR = 5;
const PENDING_MAX = 500;
const PER_HOUR_ALL = 60;
const KEEP_DECIDED = 30 * 24 * 3_600_000;
const HOUR = 3_600_000;
const fail = (code: string): never => { throw new Error(code); };

/** The key the per-address limit counts by: IPv6 by its /48 (a site or subscriber owns that much), IPv4 and anything unrecognised as is. */
export function ipKey(ip: string): string {
  const mapped = /^::ffff:(\d+\.\d+\.\d+\.\d+)$/i.exec(ip);
  if (mapped) return mapped[1];
  const a = ip.split('%')[0].replace(/\/\d+$/, '');
  if (!/^[0-9a-f:]+$/i.test(a) || !a.includes(':') || (a.match(/::/g) ?? []).length > 1) return ip;
  const [head, tail] = a.split('::');
  const h = head ? head.split(':') : [];
  const t = tail === undefined ? [] : tail ? tail.split(':') : [];
  if (tail === undefined ? h.length !== 8 : h.length + t.length > 7) return ip;
  const groups = tail === undefined ? h : [...h, ...Array(8 - h.length - t.length).fill('0'), ...t];
  return groups.slice(0, 3).map((g) => parseInt(g, 16).toString(16)).join(':') + '::/48';
}

export type InviteRequest = { id: string; email: string; note: string; createdAt: number };
type Row = { id: string; email: string; note: string; created_at: number };
const toRequest = (r: Row): InviteRequest => ({ id: r.id, email: r.email, note: r.note, createdAt: r.created_at });

/** Stores a request. `{ ok: true }` for any valid address, stored or not; `bad-email` only for a malformed one. */
export function submitRequest(db: Db, rawEmail: unknown, rawNote: unknown, ip: string, now: number): { ok: true } | { ok: false; error: 'bad-email' } {
  const email = String(rawEmail ?? '').trim().toLowerCase();
  if (!EMAIL.test(email) || email.length > 254) return { ok: false, error: 'bad-email' };
  const note = String(rawNote ?? '').trim().slice(0, NOTE_MAX);
  const n = (sql: string, ...a: (string | number)[]) => (db.prepare(sql).get(...a) as { n: number }).n;
  db.prepare("DELETE FROM invite_requests WHERE state != 'pending' AND created_at < ?").run(now - KEEP_DECIDED);
  const key = ipKey(ip);
  const isMember = n("SELECT COUNT(*) AS n FROM members WHERE email = ? AND removed_at IS NULL", email) > 0;
  const already = n("SELECT COUNT(*) AS n FROM invite_requests WHERE email = ? AND state = 'pending'", email) > 0;
  const fromIp = n('SELECT COUNT(*) AS n FROM invite_requests WHERE ip = ? AND created_at > ?', key, now - HOUR);
  const lastHour = n('SELECT COUNT(*) AS n FROM invite_requests WHERE created_at > ?', now - HOUR);
  const pending = n("SELECT COUNT(*) AS n FROM invite_requests WHERE state = 'pending'");
  const skip = isMember || already || fromIp >= PER_IP_HOUR || lastHour >= PER_HOUR_ALL || pending >= PENDING_MAX;
  // The same INSERT runs either way (rolled back when skipped), so the reply takes as long for a member or a repeat as for a new address.
  db.exec('BEGIN');
  try {
    db.prepare('INSERT INTO invite_requests (id, email, note, ip, created_at) VALUES (?, ?, ?, ?, ?)').run(randomUUID(), email, note, key, now);
  } finally {
    db.exec(skip ? 'ROLLBACK' : 'COMMIT');
  }
  return { ok: true };
}

/** Pending requests, oldest first. */
export function listRequests(db: Db): InviteRequest[] {
  return (db.prepare("SELECT id, email, note, created_at FROM invite_requests WHERE state = 'pending' ORDER BY created_at, id").all() as Row[]).map(toRequest);
}

function pendingRow(db: Db, actorId: string, id: string): Row {
  const me = db.prepare('SELECT email FROM members WHERE id = ? AND removed_at IS NULL').get(actorId) as { email: string } | undefined;
  if (!me || !isAdmin(db, me.email)) fail('not-admin');
  return (db.prepare("SELECT id, email, note, created_at FROM invite_requests WHERE id = ? AND state = 'pending'").get(id) as Row | undefined) ?? fail('not-found');
}

/** Makes a normal invite for the request (admins only) and closes the request. The caller mails the invite. */
export function approveRequest(db: Db, actorId: string, id: string, now: number): { invite: Invite; token: string } {
  const r = pendingRow(db, actorId, id);
  const member = db.prepare('SELECT 1 AS x FROM members WHERE email = ? AND removed_at IS NULL').get(r.email);
  if (member) {
    db.prepare("UPDATE invite_requests SET state = 'dismissed' WHERE id = ?").run(id);
    fail('already-member');
  }
  // createInvite replaces a waiting invite, so carry its role over (an admin invite must not turn into a member one).
  const waiting = listInvites(db, now).find((i) => i.email === r.email);
  const made = createInvite(db, actorId, r.email, waiting?.role ?? 'member', now);
  db.prepare("UPDATE invite_requests SET state = 'approved' WHERE id = ?").run(id);
  return made;
}

/** Closes the request without inviting (admins only). */
export function dismissRequest(db: Db, actorId: string, id: string): void {
  pendingRow(db, actorId, id);
  db.prepare("UPDATE invite_requests SET state = 'dismissed' WHERE id = ?").run(id);
}

/** Closes every pending request at once (admins only); how many it closed. */
export function dismissAll(db: Db, actorId: string): number {
  const me = db.prepare('SELECT email FROM members WHERE id = ? AND removed_at IS NULL').get(actorId) as { email: string } | undefined;
  if (!me || !isAdmin(db, me.email)) fail('not-admin');
  return Number(db.prepare("UPDATE invite_requests SET state = 'dismissed' WHERE state = 'pending'").run().changes);
}
