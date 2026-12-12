// Uploads waiting for the network: a photo, clip (with its track and depth) or voice note made for a cave kept on the
// CaveCAD server is kept in this device's page store first, always, and listed here until the server has confirmed it.
// A phone in a cave with no signal keeps every recording; the list is sent when the network comes back. Kept on this
// device only (localStorage), never in the cave. Browser-free (the storage and the sending are handed in), so it runs
// under node (tests/uploadqueue.check.ts). The browser side is keep-file.svelte.ts.
import type { KeyValueStorage } from './local-pages.ts';

/** One file waiting to go to the server: the shelf record whose page store holds its bytes, and its package path. */
export interface PendingUpload {
  /** The shelf record id the bytes are kept under (idbPages). */
  store: string;
  /** The package path (`images/<id>.jpg`, `audio/<id>.m4a`, ...). */
  path: string;
  /** SHA-256 of the bytes, hex. */
  sha: string;
  size: number;
}

const KEY = 'cavecad.uploads.pending';

/** The uploads still waiting on this device. */
export function readQueue(storage: KeyValueStorage | null): PendingUpload[] {
  if (!storage) return [];
  try {
    const v = JSON.parse(storage.getItem(KEY) ?? '[]') as unknown;
    return Array.isArray(v) ? v.filter((x): x is PendingUpload => !!x && typeof x === 'object' && typeof x.store === 'string' && typeof x.path === 'string') : [];
  } catch {
    return [];
  }
}

/** Keeps the waiting uploads. False when nothing was kept. */
export function writeQueue(storage: KeyValueStorage | null, list: PendingUpload[]): boolean {
  if (!storage) return false;
  try {
    if (list.length) storage.setItem(KEY, JSON.stringify(list));
    else storage.removeItem(KEY);
    return true;
  } catch {
    return false;
  }
}

const same = (a: PendingUpload, b: PendingUpload) => a.store === b.store && a.path === b.path;

/** The list with `item` waiting (a file at the same path of the same cave is replaced: its newest bytes go). */
export const queueAdd = (list: PendingUpload[], item: PendingUpload): PendingUpload[] => [...list.filter((x) => !same(x, item)), item];

/** The list without `item`, only when it still names the same bytes (a newer file at the path keeps waiting). */
export const queueDrop = (list: PendingUpload[], item: PendingUpload): PendingUpload[] => list.filter((x) => !(same(x, item) && x.sha === item.sha));

/** What sending the queue needs: the cave's server id (from its shelf record; '' while it has none), the bytes, and the send. */
export interface QueueDeps {
  roomOf(store: string): string;
  /** The kept bytes, or null when this device no longer has them. */
  bytes(store: string, path: string): Promise<Blob | null>;
  /** True only when the server confirmed it kept the file. */
  send(room: string, path: string, blob: Blob): Promise<boolean>;
}

/**
 * Sends every waiting upload it can, one at a time. An upload leaves the list only when the server confirmed it; one that
 * failed, or whose cave has no server id yet, keeps waiting. One whose bytes this device no longer has is dropped (there
 * is nothing left to send) and named in `gone`. The local bytes are never touched here.
 */
export async function drainQueue(list: PendingUpload[], deps: QueueDeps): Promise<{ left: PendingUpload[]; sent: PendingUpload[]; gone: PendingUpload[] }> {
  const left: PendingUpload[] = [];
  const sent: PendingUpload[] = [];
  const gone: PendingUpload[] = [];
  for (const item of list) {
    const room = deps.roomOf(item.store);
    if (!room) {
      left.push(item);
      continue;
    }
    let blob: Blob | null = null;
    try {
      blob = await deps.bytes(item.store, item.path);
    } catch {
      left.push(item); // storage busy or blocked now: tried again later
      continue;
    }
    if (!blob) {
      gone.push(item);
      continue;
    }
    let ok = false;
    try {
      ok = await deps.send(room, item.path, blob);
    } catch {
      ok = false;
    }
    (ok ? sent : left).push(item);
  }
  return { left, sent, gone };
}

/** The line for a file kept on this device that is still to go to the server. */
export function waitingWords(what: string): string {
  return `The ${what} is kept on this device and will be uploaded when the network is back.`;
}
