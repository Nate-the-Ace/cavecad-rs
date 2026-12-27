// The desktop app's sign-in hand-off: after someone signs in in the browser, the server gives the browser a
// one-time code for cavecad://auth. Only the app that made the PKCE challenge can redeem it (its verifier), once,
// within a minute; it gets a desktop session back. CaveStudio does the same with cavestudio://auth (studio.ts).
import { createHash, randomBytes } from 'node:crypto';
import type { Db } from './db.ts';
import type { Identity } from './members.ts';

/** The app a code was made for; only that app's token route takes it. */
export type HandoffApp = 'cavecad' | 'cavestudio';

const hash = (t: string) => createHash('sha256').update(t).digest('hex');

export function createHandoff(db: Db, who: Identity, challenge: string, now: number, app: HandoffApp = 'cavecad'): string {
  const code = randomBytes(24).toString('base64url');
  db.prepare('DELETE FROM handoffs WHERE expires_at < ?').run(now - 3_600_000);
  db.prepare('INSERT INTO handoffs (code_hash, challenge, email, name, provider, expires_at, app) VALUES (?, ?, ?, ?, ?, ?, ?)').run(hash(code), challenge, who.email, who.name, who.provider, now + 60_000, app);
  return code;
}

export function redeemHandoff(db: Db, code: string, verifier: string, now: number, app: HandoffApp = 'cavecad'): Identity | null {
  const row = db.prepare('SELECT challenge, email, name, provider, expires_at, used_at, app FROM handoffs WHERE code_hash = ?').get(hash(String(code))) as
    | { challenge: string; email: string; name: string; provider: Identity['provider']; expires_at: number; used_at: number | null; app: string }
    | undefined;
  if (!row || row.used_at !== null || row.expires_at <= now || row.app !== app) return null;
  if (createHash('sha256').update(String(verifier)).digest('base64url') !== row.challenge) return null;
  const upd = db.prepare('UPDATE handoffs SET used_at = ? WHERE code_hash = ? AND used_at IS NULL').run(now, hash(String(code)));
  if (Number(upd.changes) !== 1) return null;
  return { email: row.email, name: row.name, provider: row.provider, subject: 'session' };
}
