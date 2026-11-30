// Room chat: notes people on a cave leave for each other in one of its rooms. A cave's owners read and write every
// room's notes (the Private room is theirs alone); a guest only the rooms they are on, watchers included (a note is
// talk about the cave, not an edit to it). Plain text kept on the server, so only open caves have notes.

import type { Db } from './db.ts';
import { accessOf, caveStorage } from './rooms.ts';

/** The longest note kept, in characters. */
export const NOTE_MAX = 2000;
/** How many of a room's newest notes one read returns. */
export const NOTES_PAGE = 200;

export type Note = { id: number; memberId: string; name: string; colour: string; text: string; at: number };

const fail = (code: string): never => {
  throw new Error(code);
};

/** May this member read and write this room's notes? `not-found` for a room or cave they cannot see. */
function requireRoom(db: Db, memberId: string, caveId: string, roomId: string): void {
  const access = accessOf(db, memberId, caveId);
  if (!access) fail('not-found');
  const room = db.prepare('SELECT kind FROM rooms WHERE id = ? AND cave_id = ?').get(roomId, caveId) as { kind: string } | undefined;
  if (!room) fail('not-found');
  if (access === 'owner') return;
  if (!db.prepare('SELECT 1 FROM room_guests WHERE room_id = ? AND member_id = ?').get(roomId, memberId)) fail('not-found');
}

/** A note as typed: control characters (other than line breaks) gone, ends trimmed; refused when empty or too long. */
export function cleanNote(v: unknown): string {
  if (typeof v !== 'string') fail('bad-request');
  const t = (v as string).replace(/\r\n?/g, '\n').replace(/[\u0000-\u0009\u000b-\u001f\u007f]/g, ' ').trim();
  if (!t || t.length > NOTE_MAX) fail('bad-request');
  return t;
}

/** Leaves a note in a room. Only in an open cave: a locked cave's contents stay off the server. */
export function addNote(db: Db, memberId: string, caveId: string, roomId: string, text: unknown, now: number): Note {
  requireRoom(db, memberId, caveId, roomId);
  if (caveStorage(db, memberId, caveId) !== 'open') fail('locked');
  const t = cleanNote(text);
  const id = Number(db.prepare('INSERT INTO room_notes (cave_id, room_id, member_id, text, created_at) VALUES (?, ?, ?, ?, ?)').run(caveId, roomId, memberId, t, now).lastInsertRowid);
  return roomNotes(db, memberId, caveId, roomId, [memberId]).notes.find((n) => n.id === id)!;
}

/** A room's newest notes, oldest first, with the pictures of writers not in `have`. */
export function roomNotes(db: Db, memberId: string, caveId: string, roomId: string, have: string[] = []): { notes: Note[]; faces: Record<string, string | null> } {
  requireRoom(db, memberId, caveId, roomId);
  const rows = db
    .prepare(
      `SELECT n.id, n.member_id, n.text, n.created_at, m.display_name, m.colour, m.avatar FROM room_notes n JOIN members m ON m.id = n.member_id
       WHERE n.room_id = ? ORDER BY n.id DESC LIMIT ?`,
    )
    .all(roomId, NOTES_PAGE) as { id: number; member_id: string; text: string; created_at: number; display_name: string; colour: string; avatar: string | null }[];
  const known = new Set(have);
  const faces: Record<string, string | null> = {};
  for (const r of rows) if (!known.has(r.member_id)) faces[r.member_id] = r.avatar;
  return { notes: rows.reverse().map((r) => ({ id: r.id, memberId: r.member_id, name: r.display_name, colour: r.colour, text: r.text, at: r.created_at })), faces };
}

/** Takes a note away: its writer may, and so may the cave's owners. */
export function deleteNote(db: Db, memberId: string, caveId: string, roomId: string, id: number): void {
  requireRoom(db, memberId, caveId, roomId);
  const n = db.prepare('SELECT member_id FROM room_notes WHERE id = ? AND room_id = ?').get(id, roomId) as { member_id: string } | undefined;
  if (!n) fail('not-found');
  if (n!.member_id !== memberId && accessOf(db, memberId, caveId) !== 'owner') fail('not-found');
  db.prepare('DELETE FROM room_notes WHERE id = ?').run(id);
}

/** The newest note's number in each room of the cave this member can see (to tell what is unread). */
export function notesSummary(db: Db, memberId: string, caveId: string): Record<string, number> {
  const access = accessOf(db, memberId, caveId);
  if (!access) fail('not-found');
  const rows = (
    access === 'owner'
      ? db.prepare('SELECT room_id, MAX(id) AS last FROM room_notes WHERE cave_id = ? GROUP BY room_id').all(caveId)
      : db
          .prepare('SELECT n.room_id, MAX(n.id) AS last FROM room_notes n JOIN room_guests g ON g.room_id = n.room_id AND g.member_id = ? WHERE n.cave_id = ? GROUP BY n.room_id')
          .all(memberId, caveId)
  ) as { room_id: string; last: number }[];
  return Object.fromEntries(rows.map((r) => [r.room_id, r.last]));
}
