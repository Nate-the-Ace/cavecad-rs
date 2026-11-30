// Room chat: notes people on a cave leave for each other in one of its rooms (apps/server/src/notes.ts). The newest
// note's number in each room arrives with every presence answer (`presence.notesLast`), so a new note shows as unread
// without a poll of its own; the Chat panel reads a room's notes when it has something newer than what it shows.

import { callServer, HttpError } from './room-client';
import { serverAccess } from './room.svelte';
import { isOneEmoji, presence, sendEmote } from './presence.svelte';

export type Note = { id: number; memberId: string; name: string; colour: string; text: string; at: number };

export const notes = $state({
  caveId: '',
  roomId: '',
  list: [] as Note[],
  /** Pictures of the writers, by member. */
  faces: {} as Record<string, string | null>,
  /** What was read last in each room of the open cave (note numbers), kept in this browser. */
  read: {} as Record<string, number>,
  problem: '',
  sending: false,
});

const READ_KEY = (cave: string) => `cavecad.notesRead.${cave}`;
function loadRead(cave: string): Record<string, number> {
  try {
    return JSON.parse(localStorage.getItem(READ_KEY(cave)) ?? '{}') as Record<string, number>;
  } catch {
    return {};
  }
}

/** Rooms with notes newer than this person has read. */
export const unreadRooms = (): string[] => Object.entries(presence.notesLast).filter(([room, last]) => last > (notes.read[room] ?? 0)).map(([room]) => room);

/** Marks a room's notes read up to `id`. */
export function markRead(room: string, id: number) {
  if (!notes.caveId || (notes.read[room] ?? 0) >= id) return;
  notes.read = { ...notes.read, [room]: id };
  try {
    localStorage.setItem(READ_KEY(notes.caveId), JSON.stringify(notes.read));
  } catch {
    // remembered for this page only
  }
}

/** Follows the open cave: its read marks come from this browser. */
export function useCave(cave: string) {
  if (cave === notes.caveId) return;
  Object.assign(notes, { caveId: cave, roomId: '', list: [], problem: '', read: cave ? loadRead(cave) : {} });
}

const WORDS: Record<string, string> = {
  locked: 'This cave is still locked from before caves moved to the server. Open it once on your own computer to unlock it; then notes can be left here.',
  'not-found': "You aren't on this room any more.",
  'bad-request': 'A note is up to 2000 characters.',
};
const words = (e: unknown) => (e instanceof HttpError ? (WORDS[e.code] ?? `The server refused it (${e.code}).`) : "Can't reach the CaveCAD server. Try again in a moment.");

let reading = 0;
/** Reads a room's newest notes. */
export async function readNotes(room: string): Promise<void> {
  const cave = notes.caveId;
  const n = ++reading;
  if (!cave || !room) return;
  if (notes.roomId !== room) Object.assign(notes, { roomId: room, list: [], problem: '' });
  const access = await serverAccess();
  if (!access || n !== reading) return;
  try {
    const have = Object.keys(notes.faces).join(',');
    const r = await callServer<{ notes: Note[]; faces: Record<string, string | null> }>(access, 'GET', `/api/caves/${cave}/rooms/${room}/notes${have ? `?have=${encodeURIComponent(have)}` : ''}`);
    if (n !== reading || notes.caveId !== cave || notes.roomId !== room) return;
    notes.faces = { ...notes.faces, ...r.faces };
    notes.list = r.notes;
    notes.problem = '';
  } catch (e) {
    if (n === reading) notes.problem = words(e);
  }
}

/** Leaves a note in the room shown. A note that is one emoji also pops up over this person's face for whoever is here. */
export async function sendNote(text: string): Promise<boolean> {
  const t = text.trim();
  const { caveId: cave, roomId: room } = notes;
  if (!t || !cave || !room) return false;
  const access = await serverAccess();
  if (!access) return false;
  notes.sending = true;
  try {
    const r = await callServer<{ note: Note }>(access, 'POST', `/api/caves/${cave}/rooms/${room}/notes`, { text: t });
    if (notes.roomId === room) notes.list = [...notes.list, r.note];
    markRead(room, r.note.id);
    if (isOneEmoji(t)) sendEmote(t);
    notes.problem = '';
    return true;
  } catch (e) {
    notes.problem = words(e);
    return false;
  } finally {
    notes.sending = false;
  }
}

/** Takes a note away (its writer, or one of the cave's owners). */
export async function removeNote(id: number): Promise<void> {
  const { caveId: cave, roomId: room } = notes;
  const access = await serverAccess();
  if (!access || !cave || !room) return;
  try {
    await callServer(access, 'DELETE', `/api/caves/${cave}/rooms/${room}/notes/${id}`);
    notes.list = notes.list.filter((n) => n.id !== id);
  } catch (e) {
    notes.problem = words(e);
  }
}
