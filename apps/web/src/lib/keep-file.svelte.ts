// Keeping a new photo, clip (its track and depth too) or voice note, the one way for every cave: in this device's page
// store first, always (under the open cave's shelf record), so nothing made in a cave with no signal is ever lost. A
// cave kept on the CaveCAD server then has it uploaded from that local copy: at once when the network is there, else it
// waits in the upload queue (upload-queue.ts) and is sent when the network comes back. The local bytes stay: they are
// what this device shows, plays and puts in a sync file. Before a new cave has its shelf id the file is held in memory
// and stored as soon as it has one.
import { untrack } from 'svelte';
import { engine, engineLoaded } from './engine';
import { shelf } from './shelf.svelte';
import { idbPages } from './local-pages-idb';
import { planAdd, storageMessage, type KeyValueStorage } from './local-pages';
import { cannotAdd, onServer, pages, putPage, refreshPages } from './cave-pages.svelte';
import { missingOnServer } from './server-files';
import { drainQueue, queueAdd, queueDrop, readQueue, waitingWords, writeQueue, type PendingUpload } from './upload-queue';
import { sha256Hex } from './photo-files';

function storage(): KeyValueStorage | null {
  try {
    return typeof localStorage === 'undefined' ? null : localStorage;
  } catch {
    return null;
  }
}

export const uploads = $state({
  /** Files kept on this device still to go to the server. */
  waiting: 0,
});

/** Files made before a new cave had its shelf id, by path, with whether they go to the server: stored once it has one. */
const held = new Map<string, { blob: Blob; server: boolean }>();

/** A file held in memory for the open cave (not stored yet), or undefined. */
export const heldFile = (path: string): Blob | undefined => held.get(path)?.blob;

/** Forgets what was held for the cave that was open. */
export function forgetHeld(): void {
  held.clear();
}

/** Whether the queue names `path` of the open cave (kept here, not on the server yet). */
export function isWaiting(path: string): boolean {
  const id = shelf.currentId;
  return !!id && readQueue(storage()).some((q) => q.store === id && q.path === path);
}

function enqueue(item: PendingUpload): void {
  writeQueue(storage(), queueAdd(readQueue(storage()), item));
  uploads.waiting = readQueue(storage()).length;
}

/**
 * Keeps `file` at package path `path` of the open cave: in the page store (or held in memory before the cave has a shelf
 * id), then, for a server cave, on the server (now, or queued until the network is back). `kept` false only when it is
 * kept nowhere (the caller still has the bytes and offers to try again). `what` names it in messages (`photo`, `voice note`).
 */
export async function keepFile(path: string, file: Blob, sha: string, what: string): Promise<{ kept: boolean; message: string }> {
  const server = onServer();
  const id = shelf.currentId;
  let local = false;
  let message = '';
  if (!id) {
    held.set(path, { blob: file, server }); // a cave just started: stored as soon as it has its shelf id
    local = true;
  } else {
    try {
      const plan = planAdd(await idbPages.list(id), [{ path, size: file.size }]);
      if (plan.accept.length) {
        await idbPages.put(id, path, file, { sha, type: file.type });
        local = true;
      } else message = plan.reason;
    } catch (e) {
      message = storageMessage(e);
    }
  }
  if (!server) return { kept: local, message };
  if (local && id) enqueue({ store: id, path, sha, size: file.size }); // listed before it is sent: a crash mid-upload still sends it
  const sent = !!(await putPage(path, file).catch(() => null));
  if (sent) {
    if (local && id) {
      writeQueue(storage(), queueDrop(readQueue(storage()), { store: id, path, sha, size: file.size }));
      uploads.waiting = readQueue(storage()).length;
    }
    return { kept: true, message: local ? '' : message };
  }
  if (local) return { kept: true, message: waitingWords(what) };
  return { kept: false, message: `The ${what} could not be kept on this device or uploaded.${message ? ` ${message}` : ''}` };
}

/** Stores what was held in memory once the open cave has shelf id `id` (server files are queued for upload too). */
export async function flushHeld(id = shelf.currentId): Promise<string> {
  if (!id || !held.size) return '';
  const todo = [...held];
  held.clear();
  let said = '';
  let queued = false;
  for (const [path, { blob, server }] of todo) {
    try {
      const sha = await sha256Hex(blob);
      await idbPages.put(id, path, blob, { sha, type: blob.type });
      if (server) {
        enqueue({ store: id, path, sha, size: blob.size });
        queued = true;
      }
    } catch (e) {
      said = storageMessage(e);
      held.set(path, { blob, server });
    }
  }
  if (queued) void sendWaiting();
  return said;
}

/**
 * Queues every photo, clip (with its track and depth) and voice note the open server cave keeps on this device that the
 * server's list (just read) does not have: files that came in by a sync file, were kept before the cave was on the
 * server, or left the queue some other way. The server never deletes these files, so nothing removed on purpose returns.
 */
async function queueMissing(): Promise<void> {
  if (!engineLoaded()) return; // started before the engine: the cave's list is read (and this runs again) once it has
  const id = shelf.currentId;
  const cave = engine.roomId();
  if (!id || !cave || pages.cave !== cave || cannotAdd('files')) return; // the list must be this cave's, and the person able to add
  const kept = await idbPages.list(id).catch(() => null);
  if (!kept) return;
  const missing = missingOnServer(kept, [...pages.photos, ...pages.notes]);
  if (!missing.length) return;
  let list = readQueue(storage());
  for (const m of missing) if (!list.some((q) => q.store === id && q.path === m.path)) list = queueAdd(list, { store: id, ...m });
  writeQueue(storage(), list);
  uploads.waiting = list.length;
}

let sending: Promise<void> | null = null;
/** Asked for while a run was under way: one more run follows it (the open cave or its list may have changed). */
let again = false;

/** Sends what waits in the upload queue (one run at a time), and what the open server cave lacks. Only what the server confirmed leaves the queue. */
export function sendWaiting(): Promise<void> {
  if (sending) {
    again = true;
    return sending;
  }
  sending = (async () => {
    try {
      await queueMissing().catch(() => {});
      const list = readQueue(storage());
      if (!list.length) return;
      const roomOf = (store: string) => shelf.records.find((r) => r.id === store)?.roomId || (store === shelf.currentId ? engine.roomId() : '');
      const r = await drainQueue(list, {
        roomOf,
        bytes: async (store, path) => (await idbPages.get(store, path))?.blob ?? null,
        send: async (room, path, blob) => !!(await putPage(path, blob, room)),
      });
      let now = readQueue(storage()); // what was queued meanwhile stays
      for (const x of [...r.sent, ...r.gone]) now = queueDrop(now, x);
      writeQueue(storage(), now);
      for (const g of r.gone) engine.log('warn', 'file', `${g.path} was waiting to upload, but this device no longer has it.`);
    } finally {
      uploads.waiting = readQueue(storage()).length;
      sending = null;
      if (again) {
        again = false;
        void sendWaiting().catch(() => {});
      }
    }
  })();
  return sending;
}

/**
 * Sends the waiting uploads now, whenever the network comes back (the server's list is read again first, so what it lacks
 * is found), whenever a server cave's list has been read, and every minute while any wait. Call once, at start-up.
 */
export function startUploads(): () => void {
  uploads.waiting = readQueue(storage()).length;
  const go = () => void sendWaiting().catch(() => {});
  const back = () => void refreshPages().then(go, go);
  go();
  window.addEventListener('online', back);
  const timer = setInterval(() => {
    if (uploads.waiting) go();
  }, 60_000);
  const stopListed = $effect.root(() => {
    $effect(() => {
      if (pages.cave) untrack(go); // a server cave's list was read: upload what it lacks
    });
  });
  return () => {
    window.removeEventListener('online', back);
    clearInterval(timer);
    stopListed();
  };
}
