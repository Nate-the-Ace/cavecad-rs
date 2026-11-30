// Room chat: notes left in a cave's room, read and written by the people on that room (and the cave's owners).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { openDb } from '../src/db.ts';
import { createInvite, resolve, updateProfile } from '../src/members.ts';
import { addRoom, caveRooms, createCave, deleteCave, registerDevice, removeGuest, removeRoom, setGuest } from '../src/rooms.ts';
import { NOTE_MAX, addNote, deleteNote, notesSummary, roomNotes } from '../src/notes.ts';

const T = 1_800_000_000_000;
const ADMIN = 'nathan@example.com';

function people() {
  const db = openDb(':memory:');
  let owner = '';
  const join = (email: string, name: string) => {
    if (email !== ADMIN) createInvite(db, owner, email, 'member', T);
    const r = resolve(db, { email, name, provider: 'google', subject: email }, { adminEmail: ADMIN, now: T });
    return r.status === 'member' ? r.member.id : '';
  };
  owner = join(ADMIN, 'Nathan');
  const ana = join('ana@example.com', 'Ana');
  const ben = join('ben@example.com', 'Ben');
  createCave(db, owner, 'cave-open1', [], T, 'open');
  const team = addRoom(db, owner, 'cave-open1', 'Survey team', T);
  const other = addRoom(db, owner, 'cave-open1', 'Mapping', T);
  setGuest(db, owner, 'cave-open1', team, ana, 'watcher', T);
  const priv = caveRooms(db, owner, 'cave-open1').rooms.find((r) => r.kind === 'private')!.id;
  return { db, owner, ana, ben, team, other, priv };
}

test('people on a room leave notes for each other, watchers too; the owners read every room', () => {
  const { db, owner, ana, team } = people();
  addNote(db, owner, 'cave-open1', team, 'Survey B12 to B20 again, the tape was off.', T);
  addNote(db, ana, 'cave-open1', team, '  Will do on Saturday.\r\nBringing the X1.  ', T + 1);
  const seen = roomNotes(db, ana, 'cave-open1', team).notes;
  assert.deepEqual(seen.map((n) => [n.name, n.text]), [['Nathan', 'Survey B12 to B20 again, the tape was off.'], ['Ana', 'Will do on Saturday.\nBringing the X1.']]);
  assert.deepEqual(roomNotes(db, owner, 'cave-open1', team).notes.map((n) => n.id), seen.map((n) => n.id));
});

test('a room\'s notes stay inside it: no one else reads them, and the Private room is the owners\' alone', () => {
  const { db, owner, ana, ben, team, other, priv } = people();
  addNote(db, owner, 'cave-open1', other, 'Mapping only', T);
  addNote(db, owner, 'cave-open1', priv, 'Owners only', T);
  assert.throws(() => roomNotes(db, ana, 'cave-open1', other), /not-found/);
  assert.throws(() => roomNotes(db, ana, 'cave-open1', priv), /not-found/);
  assert.throws(() => addNote(db, ana, 'cave-open1', priv, 'hi', T), /not-found/);
  assert.throws(() => roomNotes(db, ben, 'cave-open1', team), /not-found/);
  assert.throws(() => roomNotes(db, owner, 'cave-other', team), /not-found/, 'a room is read only through its own cave');
  addNote(db, ana, 'cave-open1', team, 'mine', T);
  removeGuest(db, owner, 'cave-open1', team, ana, T);
  assert.throws(() => roomNotes(db, ana, 'cave-open1', team), /not-found/, 'taken off the room: no more notes');
});

test('the writer or an owner takes a note away; no one else', () => {
  const { db, owner, ana, ben, team } = people();
  setGuest(db, owner, 'cave-open1', team, ben, 'editor', T);
  const a = addNote(db, ana, 'cave-open1', team, 'from Ana', T);
  const b = addNote(db, ben, 'cave-open1', team, 'from Ben', T);
  assert.throws(() => deleteNote(db, ben, 'cave-open1', team, a.id), /not-found/);
  deleteNote(db, ana, 'cave-open1', team, a.id);
  deleteNote(db, owner, 'cave-open1', team, b.id);
  assert.equal(roomNotes(db, owner, 'cave-open1', team).notes.length, 0);
});

test('notes are checked, pictures come once, and the summary says the newest per room the reader can see', () => {
  const { db, owner, ana, team, other } = people();
  for (const bad of ['', '   ', 'x'.repeat(NOTE_MAX + 1), 5]) assert.throws(() => addNote(db, owner, 'cave-open1', team, bad, T), /bad-request/);
  updateProfile(db, owner, { avatar: 'data:image/jpeg;base64,AAAA' });
  const n = addNote(db, owner, 'cave-open1', team, 'hello', T);
  addNote(db, owner, 'cave-open1', other, 'elsewhere', T);
  assert.deepEqual(roomNotes(db, ana, 'cave-open1', team).faces, { [owner]: 'data:image/jpeg;base64,AAAA' });
  assert.deepEqual(roomNotes(db, ana, 'cave-open1', team, [owner]).faces, {});
  assert.deepEqual(notesSummary(db, ana, 'cave-open1'), { [team]: n.id });
  assert.equal(Object.keys(notesSummary(db, owner, 'cave-open1')).length, 2);
});

test('a locked cave takes no notes; a removed room or cave takes its notes with it', () => {
  const { db, owner, team, other } = people();
  const dev = registerDevice(db, owner, ('P'.repeat(30) + 1).padEnd(43, 'x'), T).id;
  createCave(db, owner, 'cave-lock1', [{ device: dev, wrapped: 'w'.repeat(40) }], T);
  const room = addRoom(db, owner, 'cave-lock1', 'Team', T);
  assert.throws(() => addNote(db, owner, 'cave-lock1', room, 'secret', T), /locked/);
  addNote(db, owner, 'cave-open1', other, 'gone soon', T);
  removeRoom(db, owner, 'cave-open1', other, T);
  addNote(db, owner, 'cave-open1', team, 'gone with the cave', T);
  deleteCave(db, owner, 'cave-open1', T);
  assert.equal((db.prepare('SELECT COUNT(*) AS n FROM room_notes').get() as { n: number }).n, 0);
});
