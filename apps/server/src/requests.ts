// Invite requests: a person with no account asks to be invited. Anyone may ask; only an admin decides. The reply to
// a valid address is always the same, so the form neither says who is a member nor who has asked already.
import { randomUUID } from 'node:crypto';
import type { Db } from './db.ts';
import { createInvite, isAdmin, type Invite } from './members.ts';

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
const NOTE_MAX = 500;
const PER_IP_HOUR = 5;
const PENDING_MAX = 500;
const HOUR = 3_600_000;
const fail = (code: string): never => { throw new Error(code); };

export type InviteRequest = { id: string; email: string; note: string; createdAt: number };
type Row = { id: string; email: string; note: string; created_at: number };
const toRequest = (r: Row): InviteRequest => ({ id: r.id, email: r.email, note: r.note, createdAt: r.created_at });

/** Stores a request. `{ ok: true }` for any valid address, stored or not; `bad-email` only for a malformed one. */
export function submitRequest(db: Db, rawEmail: unknown, rawNote: unknown, ip: string, now: number): { ok: true } | { ok: false; error: 'bad-email' } {
  const email = String(rawEmail ?? '').trim().toLowerCase();
  if (!EMAIL.test(email) || email.length > 254) return { ok: false, error: 'bad-email' };
  const note = String(rawNote ?? '').trim().slice(0, NOTE_MAX);
  const n = (sql: string, ...a: (string | number)[]) => (db.prepare(sql).get(...a) as { n: number }).n;
  const isMember = n("SELECT COUNT(*) AS n FROM members WHERE email = ? AND removed_at IS NULL", email) > 0;
  const already = n("SELECT COUNT(*) AS n FROM invite_requests WHERE email = ? AND state = 'pending'", email) > 0;
  const fromIp = n('SELECT COUNT(*) AS n FROM invite_requests WHERE ip = ? AND created_at > ?', ip, now - HOUR);
  const pending = n("SELECT COUNT(*) AS n FROM invite_requests WHERE state = 'pending'");
  if (isMember || already || fromIp >= PER_IP_HOUR || pending >= PENDING_MAX) return { ok: true };
  db.prepare('INSERT INTO invite_requests (id, email, note, ip, created_at) VALUES (?, ?, ?, ?, ?)').run(randomUUID(), email, note, ip, now);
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
  const made = createInvite(db, actorId, r.email, 'member', now);
  db.prepare("UPDATE invite_requests SET state = 'approved' WHERE id = ?").run(id);
  return made;
}

/** Closes the request without inviting (admins only). */
export function dismissRequest(db: Db, actorId: string, id: string): void {
  pendingRow(db, actorId, id);
  db.prepare("UPDATE invite_requests SET state = 'dismissed' WHERE id = ?").run(id);
}
