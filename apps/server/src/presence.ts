// Live presence: who has a cave open and where their pointer is. Each open copy posts its state every second or so
// (`POST /api/caves/:id/presence`) and gets everyone else's back in the same answer, which works the same on a host
// that cannot hold a response open (poll mode). Rows live in SQLite so every server process sees the same people.

import type { Db } from './db.ts';
import { accessOf } from './rooms.ts';

/** A copy not heard from for this long is no longer shown as here. */
export const PRESENCE_TTL_MS = 20_000;
const VIEWS = new Set(['map', 'profile', 'section']);

/** Where someone's pointer is, in a view's own metres (`ctx`: the run or station the view shows). */
export type PointerState = { view: string; ctx: string; x: number; y: number; tool: string };
/** The reactions a person can send to the others in a cave (shown over their face for a few seconds). */
export const EMOTES = ['👍', '👎', '✋', '❓', '👀', '🎉', '😂', '❤️', '🙏', '💡'] as const;
/** A reaction: which, and a number that goes up with each one sent (so the same one twice pops up twice). */
export type Emote = { e: string; n: number };
/** Someone else who has the cave open (their picture comes apart, in `faces`), with their latest reaction. */
export type Here = { device: string; memberId: string; name: string; colour: string; state: PointerState | null; emote: Emote | null; hand: number; seen: number };
/** What a post may change besides the pointer: a reaction, this copy's hand going up or down, another copy's hand
 *  lowered (cave owners only). */
export type HereChange = { emote?: Emote | null; hand?: boolean; lower?: string };
/** The answer to a presence post: everyone else here, new pictures, this copy's own hand, and whether the caller may
 *  lower other people's hands (a cave owner). */
export type HereAnswer = { people: Here[]; faces: Record<string, string | null>; hand: number; canLower: boolean };

const fail = (code: string): never => {
  throw new Error(code);
};

/** A pointer state as sent, checked: null for none, else every field of the right kind and size. */
export function cleanState(v: unknown): PointerState | null {
  if (v === null || v === undefined) return null;
  const s = v as Record<string, unknown>;
  if (typeof s !== 'object' || !VIEWS.has(s.view as string)) fail('bad-request');
  const num = (n: unknown) => (typeof n === 'number' && Number.isFinite(n) && Math.abs(n) < 1e7 ? n : fail('bad-request'));
  const str = (t: unknown, max: number) => (typeof t === 'string' && t.length <= max ? t : fail('bad-request'));
  return { view: s.view as string, ctx: str(s.ctx ?? '', 80), x: num(s.x), y: num(s.y), tool: str(s.tool ?? '', 60) };
}

/** One emoji (a flag, a skin tone, a joined family included), nothing else: what a note made of an emoji alone sends. */
export const isOneEmoji = (t: string): boolean =>
  t.length <= 16 && /^(?:\p{Regional_Indicator}{2}|\p{Extended_Pictographic}(?:\uFE0F|\p{Emoji_Modifier})?(?:\u200D\p{Extended_Pictographic}(?:\uFE0F|\p{Emoji_Modifier})?)*)$/u.test(t);

/** A reaction as sent, checked: null for none, else one emoji with a whole number. */
export function cleanEmote(v: unknown): Emote | null {
  if (v === null || v === undefined) return null;
  const o = v as Record<string, unknown>;
  if (typeof o !== 'object' || typeof o.e !== 'string' || !isOneEmoji(o.e) || !Number.isSafeInteger(o.n) || (o.n as number) < 0) fail('bad-request');
  return { e: o.e as string, n: o.n as number };
}

/**
 * Records that this device has the cave open (with its pointer, or none) and answers with everyone else there now,
 * plus the pictures of members not in `have`. Owners and guests only: anyone else is told the cave does not exist.
 */
export function beHere(db: Db, memberId: string, device: string, caveId: string, state: PointerState | null, have: string[], now: number, change: HereChange = {}): HereAnswer {
  const access = accessOf(db, memberId, caveId);
  if (!access) fail('not-found');
  const emote = change.emote ?? null;
  db.prepare('DELETE FROM presence WHERE seen < ?').run(now - PRESENCE_TTL_MS * 3);
  // a post without a reaction keeps the last one (the others may not have seen it yet)
  db.prepare(
    'INSERT INTO presence (cave_id, device_id, member_id, state, emote, seen) VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT (cave_id, device_id) DO UPDATE SET member_id = excluded.member_id, state = excluded.state, emote = COALESCE(excluded.emote, presence.emote), seen = excluded.seen',
  ).run(caveId, device, memberId, state ? JSON.stringify(state) : null, emote ? JSON.stringify(emote) : null, now);
  // a hand changes only when asked: the post that raises it, the one that lowers it, or an owner lowering someone's
  if (change.hand !== undefined) db.prepare('UPDATE presence SET hand = ? WHERE cave_id = ? AND device_id = ?').run(change.hand ? now : 0, caveId, device);
  if (change.lower) {
    if (access !== 'owner') fail('not-found');
    db.prepare('UPDATE presence SET hand = 0 WHERE cave_id = ? AND device_id = ?').run(caveId, change.lower);
  }
  const mine = (db.prepare('SELECT hand FROM presence WHERE cave_id = ? AND device_id = ?').get(caveId, device) as { hand: number } | undefined)?.hand ?? 0;
  const rows = db
    .prepare(
      `SELECT p.device_id, p.member_id, p.state, p.emote, p.hand, p.seen, m.display_name, m.colour, m.avatar FROM presence p JOIN members m ON m.id = p.member_id
       WHERE p.cave_id = ? AND p.device_id != ? AND p.member_id != ? AND p.seen >= ? AND m.removed_at IS NULL ORDER BY p.seen DESC`,
    )
    // (never the caller: not this copy, nor their own other copies, say the phone or another tab)
    .all(caveId, device, memberId, now - PRESENCE_TTL_MS) as { device_id: string; member_id: string; state: string | null; emote: string | null; hand: number; seen: number; display_name: string; colour: string; avatar: string | null }[];
  // someone taken off the cave meanwhile is not shown
  const people = rows.filter((r) => accessOf(db, r.member_id, caveId));
  const known = new Set(have);
  const faces: Record<string, string | null> = {};
  for (const r of people) if (!known.has(r.member_id)) faces[r.member_id] = r.avatar;
  return {
    people: people.map((r) => ({ device: r.device_id, memberId: r.member_id, name: r.display_name, colour: r.colour, state: r.state ? (JSON.parse(r.state) as PointerState) : null, emote: r.emote ? (JSON.parse(r.emote) as Emote) : null, hand: r.hand, seen: r.seen })),
    faces,
    hand: mine,
    canLower: access === 'owner',
  };
}

/** This device closed the cave: it is no longer shown as here. */
export function leave(db: Db, device: string, caveId: string): void {
  db.prepare('DELETE FROM presence WHERE cave_id = ? AND device_id = ?').run(caveId, device);
}
