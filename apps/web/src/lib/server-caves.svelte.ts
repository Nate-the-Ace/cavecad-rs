// The member's caves kept on the CaveCAD server, for the Cave Shelf ("On your other devices": those this shelf does
// not keep yet; "Shared with you": caves of others the member is a guest of). Caves are listed by their labels: an
// open cave's label is plain text, so any of the member's devices lists it by name and opens it at once, by fetching
// the room's snapshot and history (caves.ts `openFromServer`); no key is involved.
//
// Caves locked during rooms step 1 (until a device holding their key opens them once, which converts them to open)
// show their name only once this device has been handed the key. Such a device waits: another of the member's
// devices hands keys on when it signs in, every few minutes while open, whenever it opens that cave (room.svelte.ts),
// and whenever its shelf reads this list (no one has to do anything). While the shelf is open the list is read again
// every 15 s, and a cave someone asked to open opens by itself once its
// key has arrived or it has been converted.
import { deleteServerCave, handOverKeys, leaveServerCave, listMyCavesAndDeleted, type Role } from './room-client';
import { serverAccess } from './room.svelte';
import { forgetCave, keepLastCave, shelf, shelfRoomIds } from './shelf.svelte';
import { engine } from './engine';
import { can } from './can.svelte';
import { closeOpenCave, openFromServer, openKept } from './caves';
import type { CaveSummary } from './engine';

export type OtherCave = {
  id: string;
  /** When its room was made (ms). */
  createdAt: number;
  /** It can be opened here now: an open cave always, a locked one when this device has its key. */
  hasKey: boolean;
  /** The name from its label, or null when the label is not readable here yet. */
  name: string | null;
  summary: CaveSummary | null;
  /** The shelf record that keeps it on this computer, or '' when this shelf does not have it. */
  shelfId: string;
  /** What the member is in it: its owner, or a guest (editor or watcher). */
  role: Role;
  /** Whose cave it is (its first owner's name), for caves shared with the member. */
  ownerName: string;
};

export const serverCaves = $state({
  /** Every cave of the member's on the server, newest first. */
  all: [] as OtherCave[],
  /** Those this shelf does not keep yet (the Cave Shelf's "On your other devices"). */
  list: [] as OtherCave[],
  /** Signed in and the server answered: the lists are what the server holds. */
  loaded: false,
  /** Why the lists could not be read ('' when they could). */
  problem: '',
  /** A cave being fetched now. */
  opening: '',
  /** A locked cave someone asked to open that is waiting for its key: it opens by itself once it can. */
  waitingFor: '',
});

/** Reads a label: `{name, summary?}` as JSON text, or null. */
function readLabel(text: string | null): { name: string | null; summary: CaveSummary | null } {
  if (!text) return { name: null, summary: null };
  try {
    const v = JSON.parse(text) as { name?: unknown; summary?: unknown };
    return { name: typeof v.name === 'string' && v.name ? v.name : null, summary: v.summary && typeof v.summary === 'object' ? (v.summary as CaveSummary) : null };
  } catch {
    return { name: null, summary: null };
  }
}

let reading: Promise<void> | null = null;

/** Reads the member's caves on the server again. Needs the engine loaded. */
export function refreshServerCaves(): Promise<void> {
  if (!can('server')) {
    serverCaves.all = [];
    serverCaves.list = [];
    return Promise.resolve();
  }
  reading ??= (async () => {
    try {
      const access = await serverAccess();
      if (!access) {
        Object.assign(serverCaves, { all: [], list: [], loaded: false });
        return;
      }
      void handOverKeys(access).catch(() => 0); // this device may hold keys another one is waiting for
      const { caves, deleted } = await listMyCavesAndDeleted(access);
      await shelfRoomIds(); // fills in the room id of records kept before rooms
      // A cave its owner deleted (here, on another device, or someone who shared it) leaves this shelf too.
      for (const rec of shelf.records.filter((r) => r.roomId && deleted.includes(r.roomId))) {
        await forgetCave(rec.id);
        engine.log('info', 'file', `“${rec.name}” was deleted by its owner, so it was taken off this computer too.`);
      }
      const shelfIdOf = (room: string) => shelf.records.find((r) => r.roomId === room)?.id ?? '';
      serverCaves.all = caves
        .map((c) => ({ id: c.id, createdAt: c.createdAt, hasKey: c.hasKey, ...readLabel(c.label), shelfId: shelfIdOf(c.id), role: c.role, ownerName: c.ownerName }))
        .reverse();
      serverCaves.list = serverCaves.all.filter((c) => !c.shelfId);
      serverCaves.loaded = true;
      serverCaves.problem = '';
      const want = serverCaves.waitingFor;
      if (want && !serverCaves.list.some((c) => c.id === want)) serverCaves.waitingFor = '';
      else if (want && serverCaves.list.some((c) => c.id === want && c.hasKey) && !serverCaves.opening) void openServerCave(want);
    } catch {
      serverCaves.problem = "Can't reach the CaveCAD server.";
    } finally {
      reading = null;
    }
  })();
  return reading;
}

/**
 * Opens one of the member's caves: from this shelf when it keeps it, else fetched from the server. One with no key
 * here yet waits and opens by itself when the key arrives. Returns a sentence when it could not, or ''.
 */
export async function openServerCave(id: string): Promise<string> {
  keepLastCave(id); // opened from the shelf: the account's last cave, whatever happens next
  if (serverCaves.opening) return '';
  const kept = serverCaves.all.find((c) => c.id === id)?.shelfId;
  serverCaves.opening = id;
  try {
    if (kept) return (await openKept(kept)) ?? '';
    const r = await openFromServer(id);
    if (r === 'waiting') {
      serverCaves.waitingFor = id;
      return '';
    }
    if (serverCaves.waitingFor === id) serverCaves.waitingFor = '';
    if (!r) void refreshServerCaves(); // it is on this shelf now
    return r ?? '';
  } finally {
    serverCaves.opening = '';
  }
}

/**
 * Deletes one of the member's own caves for good: from the server, and so from every device and everyone it was
 * shared with, then from this shelf. The cave open now is closed first (so its live link cannot put it back); if
 * the server is out of reach it stays closed, and kept on the shelf, for another try. A sentence when it could not, or ''.
 */
export async function deleteEverywhere(id: string): Promise<string> {
  const access = await serverAccess();
  if (!access) return "Can't reach the CaveCAD server. Check you are online and signed in, then try again.";
  if (engine.roomId() === id) await closeOpenCave();
  try {
    await deleteServerCave(access, id);
  } catch {
    return 'The cave could not be deleted. Try again in a moment.';
  }
  const kept = shelf.records.find((r) => r.roomId === id);
  if (kept) await forgetCave(kept.id);
  await refreshServerCaves();
  return '';
}

/** Takes the member off a cave someone shared with them, and off this shelf (an open one is closed first). A sentence when it could not, or ''. */
export async function leaveShared(id: string): Promise<string> {
  const access = await serverAccess();
  if (!access) return "Can't reach the CaveCAD server. Check you are online and signed in, then try again.";
  if (engine.roomId() === id) await closeOpenCave();
  try {
    await leaveServerCave(access, id);
  } catch {
    return 'Could not leave the cave. Try again in a moment.';
  }
  const kept = shelf.records.find((r) => r.roomId === id);
  if (kept) await forgetCave(kept.id);
  await refreshServerCaves();
  return '';
}
