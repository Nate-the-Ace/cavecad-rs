// CaveStudio's sign-in: a separate app that reads caves and never changes them. Its sessions live in their own table,
// so nothing that knows only web and desktop sessions (an older server put back, the downloads) can take one for a full
// sign-in, and api.ts answers one only on the routes listed in `studioMay`.
import { createHash, randomBytes } from 'node:crypto';
import type { Db } from './db.ts';
import type { Identity } from './members.ts';
import { SESSION_MS } from './sessions.ts';

const hash = (t: string) => createHash('sha256').update(t).digest('hex');
const norm = (e: string) => e.trim().toLowerCase();

/** Starts a CaveStudio session for `who`; gives back the token (never stored). */
export function createStudioSession(db: Db, who: Identity, now: number): string {
  db.prepare('DELETE FROM studio_sessions WHERE expires_at < ?').run(now - SESSION_MS);
  const token = randomBytes(32).toString('base64url');
  db.prepare('INSERT INTO studio_sessions (token_hash, email, name, provider, created_at, expires_at) VALUES (?, ?, ?, ?, ?, ?)')
    .run(hash(token), norm(who.email), who.name.slice(0, 80), who.provider, now, now + SESSION_MS);
  return token;
}

/** Who a live CaveStudio session belongs to, or null. */
export function findStudioSession(db: Db, token: string, now: number): Identity | null {
  if (!token) return null;
  const r = db.prepare('SELECT email, name, provider FROM studio_sessions WHERE token_hash = ? AND revoked_at IS NULL AND expires_at > ?').get(hash(token), now) as
    | { email: string; name: string; provider: Identity['provider'] }
    | undefined;
  return r ? { email: r.email, name: r.name || r.email.split('@')[0], provider: r.provider, subject: 'session' } : null;
}

export function revokeStudioSession(db: Db, token: string, now: number): void {
  if (token) db.prepare('UPDATE studio_sessions SET revoked_at = ? WHERE token_hash = ? AND revoked_at IS NULL').run(now, hash(token));
}

/** Everything a CaveStudio session may ask: who it belongs to, the cave list, a cave's survey, and its photos and pages. All reads. */
export function studioMay(method: string, path: string): boolean {
  return method === 'GET' && /^\/api\/(?:studio-me|caves(?:\/[A-Za-z0-9_-]{8,64}\/(?:snapshot|stream|scans(?:\/[0-9a-f]{64})?))?)$/.test(path);
}
