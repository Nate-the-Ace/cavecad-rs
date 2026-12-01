// The Cave Shelf's store: the caves this browser keeps, each with the last summary of what is in it
// (so the shelf can list caves without reading them). A cave is kept as its cave file (the SQLite operation log,
// cavefile.ts), in IndexedDB on this machine; an open cave is saved back by itself a moment after every
// edit, so closing the page or refreshing loses nothing. The shelf itself is never uploaded (a cave's room on the
// server, with its locked copy, is room.svelte.ts; each record keeps that room's id so the shelf can tell which of
// the member's caves on the server this browser already has).
import { cave, changed, markSaved, unsaved } from './cave.svelte';
import { readOnly } from './readonly';
import { engine, type CaveSummary } from './engine';
import { currentHome, folder, type Home } from './cavefolder.svelte';
import type { Dir } from './folder-handle';
import { idbPages } from './local-pages-idb';
import { caveKeyOf, forgetRoot } from './local-pages';
import { adopt, ownerForNew, visibleTo } from './shelf-owner';
import { pack, unpack } from './cavefile';
import { refreshIdentity } from './identity';

export interface ShelfRecord {
  id: string;
  name: string;
  /** The file name it was imported from, so opening the same file again updates it instead of adding another. */
  source: string;
  favorite: boolean;
  /** Milliseconds since 1970 of the last save. */
  updated: number;
  summary: CaveSummary | null;
  /** Where its project folder is (the browser's handle to it is kept apart, under the same id), if it has one. */
  home?: { label: string; file: string; path?: string };
  /** The cave's room on the CaveCAD server ('' for none; absent on records kept before rooms, read once from the cave). */
  roomId?: string;
  /** The member it belongs to (absent or '' for a free cave): only they see it here (shelf-owner.ts). */
  owner?: string;
}

const DB = 'cavecad-shelf';
const STARTUP_KEY = 'cavecad.shelf.startup';
/**
 * The favourite caves, by their room on the server, kept with the account (account-sync.svelte.ts) so every device shows
 * the same stars: a JSON list of room ids. Absent until this device has had one (an absent list never clears another's).
 */
export const FAVORITE_ROOMS_KEY = 'cavecad.caveFavorites';

/**
 * The cave this account opened last, by its room on the server, kept with the account (account-sync.svelte.ts) so the
 * Cave Shelf starts on it on every device. A cave with no room (kept only on this device) is not recorded here.
 */
export const LAST_CAVE_KEY = 'cavecad.lastCave';

/** The room of the cave this account opened last ('' for none known here). */
export function readLastCave(): string {
  try {
    return localStorage.getItem(LAST_CAVE_KEY) ?? '';
  } catch {
    return '';
  }
}
/** Remembers the open cave's room as the account's last opened cave (sent to the account with the other settings). */
export function keepLastCave(room: string) {
  if (!room || readLastCave() === room) return;
  try {
    localStorage.setItem(LAST_CAVE_KEY, room);
  } catch {
    /* storage unavailable */
  }
}

/** The kept list of favourite rooms, or null when this device has none yet. */
export function readFavoriteRooms(): string[] | null {
  try {
    const t = localStorage.getItem(FAVORITE_ROOMS_KEY);
    const v = t ? (JSON.parse(t) as unknown) : null;
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : null;
  } catch {
    return null;
  }
}
function keepFavoriteRooms(list: string[]) {
  const sortedList = [...new Set(list)].sort();
  shelf.favoriteRooms = sortedList;
  try {
    localStorage.setItem(FAVORITE_ROOMS_KEY, JSON.stringify(sortedList));
  } catch {
    /* storage unavailable */
  }
}

function startupSetting(): boolean {
  try {
    return localStorage.getItem(STARTUP_KEY) !== '0';
  } catch {
    return true;
  }
}

export const shelf = $state({
  /** The shelf window is showing. */
  open: false,
  records: [] as ShelfRecord[],
  /** The record the open cave is saved to ('' for a sample or a cave not yet stored). */
  currentId: '',
  /** The sample on screen (its id), until its first change makes it the person's own copy; '' otherwise. */
  sample: '',
  /** Open the shelf when the app starts. */
  startup: startupSetting(),
  /** Why the last save failed, or ''. */
  problem: '',
  /** The favourite caves by server room (kept with the account): also starred under "On your other devices". */
  favoriteRooms: (readFavoriteRooms() ?? []) as string[],
  /** When the open cave was last stored (ms), or 0. */
  storedAt: 0,
});

export function setStartup(on: boolean) {
  shelf.startup = on;
  try {
    localStorage.setItem(STARTUP_KEY, on ? '1' : '0');
  } catch {
    /* not remembered */
  }
}

function db(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const r = indexedDB.open(DB, 2);
    r.onupgradeneeded = () => {
      const names = r.result.objectStoreNames;
      if (!names.contains('meta')) r.result.createObjectStore('meta', { keyPath: 'id' });
      if (!names.contains('dxf')) r.result.createObjectStore('dxf');
      if (!names.contains('homes')) r.result.createObjectStore('homes'); // a browser's folder handles, by record id
    };
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });
}

/**
 * Who is using the shelf now: the signed-in member's id, or '' for anonymous (set from the account, App.svelte).
 * `shelf.records` holds only the caves this person may see; the others stay in IndexedDB as they are.
 */
let viewer = '';
/**
 * The record of the cave on screen when the viewer changed (a sign-in that ran out mid-edit). The list no longer shows
 * it, but edits to that cave must not be lost: they keep being saved into its own record, and only into that one.
 */
let held: ShelfRecord | null = null;

/** Sets who is using the shelf and reads the list again for them. The cave on screen stays open. */
export async function setShelfViewer(memberId: string): Promise<void> {
  if (memberId === viewer) return;
  const open = shelf.currentId ? shelf.records.find((r) => r.id === shelf.currentId) : undefined;
  if (open) held = open;
  viewer = memberId;
  await loadShelf();
}

const done = (tx: IDBTransaction) => new Promise<void>((resolve, reject) => {
  tx.oncomplete = () => resolve();
  tx.onerror = () => reject(tx.error);
  tx.onabort = () => reject(tx.error);
});

/** Reads the list of kept caves (those the person using the shelf may see). */
export async function loadShelf() {
  try {
    const d = await db();
    const who = viewer;
    let all = await new Promise<ShelfRecord[]>((resolve, reject) => {
      const r = d.transaction('meta').objectStore('meta').getAll();
      r.onsuccess = () => resolve(r.result as ShelfRecord[]);
      r.onerror = () => reject(r.error);
    });
    // a cave on some account, kept before the shelf knew owners, goes to the first member signed in here
    const adopted = adopt(all, who);
    for (const rec of adopted) await put(rec, null).catch(() => {});
    if (adopted.length) all = all.map((r) => adopted.find((a) => a.id === r.id) ?? r);
    if (who !== viewer) return; // the person changed meanwhile: their own read sets the list
    shelf.records = sorted(all.filter((r) => visibleTo(r, who)));
  } catch {
    shelf.records = [];
  }
  // the first time on this device: its own starred caves (those on the server) start the list; afterwards the list rules
  const kept = readFavoriteRooms();
  if (kept === null) {
    const mine = shelf.records.filter((r) => r.favorite && r.roomId).map((r) => r.roomId!);
    if (mine.length) keepFavoriteRooms(mine);
  } else await applyFavoriteRooms();
}

/**
 * Brings the stars on this device's caves in line with the account's list (call when the list arrives). Only caves that are
 * on the server follow it; a cave kept only here keeps its own star.
 */
export async function applyFavoriteRooms(): Promise<void> {
  const fav = new Set(readFavoriteRooms() ?? []);
  shelf.favoriteRooms = [...fav].sort();
  const changed: ShelfRecord[] = [];
  const next = shelf.records.map((r) => {
    if (!r.roomId || r.favorite === fav.has(r.roomId)) return r;
    const n = { ...r, favorite: fav.has(r.roomId) };
    changed.push(n);
    return n;
  });
  if (!changed.length) return;
  shelf.records = sorted(next);
  for (const n of changed) await put(n, null).catch(() => {});
}

/** Favourites first, then the most recently used. */
export function sorted(list: ShelfRecord[]): ShelfRecord[] {
  return [...list].sort((a, b) => Number(b.favorite) - Number(a.favorite) || b.updated - a.updated || a.name.localeCompare(b.name));
}

async function put(rec: ShelfRecord, dxf: string | Uint8Array | null) {
  const d = await db();
  const tx = d.transaction(['meta', 'dxf'], 'readwrite');
  tx.objectStore('meta').put(JSON.parse(JSON.stringify(rec)));
  if (dxf !== null) tx.objectStore('dxf').put(dxf, rec.id);
  await done(tx);
}

/** The DXF text of a kept cave. */
/** True for a cave kept in CaveCAD's own format (JSON ops); older records are DXF text. */
export const isNative = (text: string): boolean => text.trimStart().startsWith('[');

/** The kept file's bytes (the cave file), or null; only for a cave on this person's shelf. */
export async function keptBytes(id: string): Promise<Uint8Array | null> {
  if (!shelf.records.some((r) => r.id === id)) return null;
  try {
    const d = await db();
    const kept = await new Promise<unknown>((resolve) => {
      const r = d.transaction('dxf').objectStore('dxf').get(id);
      r.onsuccess = () => resolve(r.result ?? null);
      r.onerror = () => resolve(null);
    });
    return kept instanceof Uint8Array ? kept : null; // a cave kept as text by an earlier test version is not read any more
  } catch {
    return null;
  }
}

/** A kept cave's file tables as the engine takes them (`engine.syncLoadImage`), or why not. */
export async function imageOf(id: string): Promise<{ image: string } | { error: string } | null> {
  const bytes = await keptBytes(id);
  if (!bytes) return null;
  const bundle = await unpack(bytes);
  if (!bundle) return { error: 'This kept cave is not a CaveCAD file.' };
  return 'error' in bundle ? bundle : { image: bundle.image };
}

/** A kept cave's ops as JSON text (what summaries read), or null. */
export async function dxfOf(id: string): Promise<string | null> {
  const r = await imageOf(id);
  return r && 'image' in r ? engine.imageOps(r.image) : null;
}

const newId = () => (typeof crypto !== 'undefined' && 'randomUUID' in crypto ? crypto.randomUUID() : `c${Date.now()}${Math.random().toString(36).slice(2)}`);

/**
 * Stores the open cave on the shelf (a new record when it has none yet). Returns false (with
 * `shelf.problem` saying why) when the browser would not keep it.
 */
export async function storeOpenCave(source = ''): Promise<boolean> {
  if (readOnly.on) return false; // a locked cave (the offline pass is too old) is not changed here
  const summary = engine.shelfSummary();
  if (!summary) return false;
  // `shelf.records` is only what this person may see: a record kept for someone else is never found, written or merged into
  const visible = shelf.currentId ? shelf.records.find((r) => r.id === shelf.currentId) : undefined;
  // the cave on screen belongs to someone no longer signed in (the sign-in ran out): it keeps being saved into its own
  // record (no edit is lost, nothing is copied onto this person's shelf), which the list does not show
  const current = visible ?? (shelf.currentId && held?.id === shelf.currentId ? held : undefined);
  if (shelf.currentId && !current) return false;
  const existing = current ?? (source ? shelf.records.find((r) => r.source === source) : undefined);
  const roomId = engine.roomId();
  keepLastCave(roomId); // the Cave Shelf starts on it next time, on every device of this account
  // a free cave that goes onto the signed-in member's account is theirs from now on (as adopt() would do)
  const owner = existing ? existing.owner || (roomId ? viewer : '') : ownerForNew(viewer, roomId ? 'room' : 'local');
  const rec: ShelfRecord = {
    id: existing?.id ?? newId(),
    name: summary.name,
    source: existing?.source || source,
    // a cave first kept here from the server takes its star from the account's list
    favorite: existing?.favorite ?? (!!engine.roomId() && shelf.favoriteRooms.includes(engine.roomId())),
    updated: Date.now(),
    summary,
    roomId,
  };
  if (owner) rec.owner = owner;
  const home = currentHome();
  if (home) rec.home = { label: home.label, file: home.file, ...(home.kind === 'path' ? { path: home.path } : {}) };
  else if (existing?.home) rec.home = existing.home; // a folder not found today is still the cave's folder
  // What is written is the cave as it is now; an edit made while the browser stores it (the room id arriving, say)
  // stays unsaved and is kept by the next autosave.
  const at = engine.revision();
  try {
    // the cave as its own file (the operation log in SQLite): nothing lost on the way in or out
    refreshIdentity();
    const image = engine.fileImage(rec.id, rec.name, `cavecad-rs ${engine.version()}`);
    if (image.startsWith('error:')) throw new Error(image);
    await put(rec, await pack({ name: rec.name, image }));
    if (home?.kind === 'handle') await putHandle(rec.id, home.handle);
  } catch {
    shelf.problem = 'This browser would not keep the cave (storage is full or blocked). Save a file to be safe.';
    return false;
  }
  if (home && homeWriter) {
    // the cave file in its folder is the cave: it is written every time the shelf copy is
    try {
      await homeWriter(home);
      folder.problem = '';
    } catch (e) {
      const problem = `The cave could not be written to its folder (${home.label}): ${e instanceof Error ? e.message : String(e)}`;
      if (problem !== folder.problem) engine.log('error', 'file', problem); // said once, not after every edit
      folder.problem = problem;
    }
  }
  shelf.problem = '';
  // a changed sample is now the person's own copy on the shelf; the sample itself stays as it was
  if (shelf.sample && !existing) engine.log('info', 'file', `Your changes to the sample are kept as your own copy: ${rec.name}`);
  shelf.sample = '';
  shelf.currentId = rec.id;
  shelf.storedAt = rec.updated;
  const others = shelf.records.filter((r) => r.id !== rec.id);
  shelf.records = sorted(visibleTo(rec, viewer) ? [...others, rec] : others); // the person may have changed meanwhile
  if (held?.id === rec.id) held = rec;
  markSaved(at);
  return true;
}

let homeWriter: ((home: Home) => Promise<void>) | null = null;

/** How the open cave's file is written into its folder (set by `files.ts`, which packs the file). */
export function setHomeWriter(write: (home: Home) => Promise<void>) {
  homeWriter = write;
}

async function putHandle(id: string, handle: Dir) {
  const d = await db();
  const tx = d.transaction('homes', 'readwrite');
  tx.objectStore('homes').put(handle, id);
  await done(tx);
}

/** A kept cave's folder, as a place to read and write, or `null` (none, or this browser lost its handle). */
export async function homeOf(rec: ShelfRecord): Promise<Home | null> {
  const h = rec.home;
  if (!h) return null;
  if (h.path) return { kind: 'path', path: h.path, file: h.file, label: h.label };
  try {
    const d = await db();
    const handle = await new Promise<Dir | null>((resolve) => {
      const r = d.transaction('homes').objectStore('homes').get(rec.id);
      r.onsuccess = () => resolve((r.result as Dir | undefined) ?? null);
      r.onerror = () => resolve(null);
    });
    return handle ? { kind: 'handle', handle, file: h.file, label: h.label } : null;
  } catch {
    return null;
  }
}

/** Gives a kept cave a (new) folder, or takes its folder away (`null`: kept in this browser only). */
export async function setRecordHome(id: string, home: Home | null) {
  const rec = shelf.records.find((r) => r.id === id);
  if (!rec) return;
  const next: ShelfRecord = { ...rec };
  if (home) next.home = { label: home.label, file: home.file, ...(home.kind === 'path' ? { path: home.path } : {}) };
  else delete next.home;
  await put(next, null);
  const d = await db();
  const tx = d.transaction('homes', 'readwrite');
  if (home?.kind === 'handle') tx.objectStore('homes').put(home.handle, id);
  else tx.objectStore('homes').delete(id);
  await done(tx);
  shelf.records = sorted(shelf.records.map((r) => (r.id === id ? next : r)));
}

/** Removes a cave from the shelf (only the copy kept in this browser). */
export async function forgetCave(id: string) {
  const rec = shelf.records.find((r) => r.id === id);
  if (!rec) return; // only a cave on this person's shelf
  try {
    // the desktop app's remembered scans folder for this cave goes too (the folder itself is untouched)
    forgetRoot(localStorage, caveKeyOf('local', id));
    if (rec.roomId) forgetRoot(localStorage, caveKeyOf('room', rec.roomId));
  } catch {
    /* no storage */
  }
  try {
    const d = await db();
    const tx = d.transaction(['meta', 'dxf', 'homes'], 'readwrite');
    tx.objectStore('meta').delete(id);
    tx.objectStore('dxf').delete(id);
    tx.objectStore('homes').delete(id); // the folder on disk is untouched
    await done(tx);
  } catch {
    /* nothing to forget */
  }
  await idbPages.clearCave(id).catch(() => {}); // the scan pages kept with it in this browser go too
  if (shelf.currentId === id) shelf.currentId = '';
  shelf.records = shelf.records.filter((r) => r.id !== id);
}

/** Stars or unstars a cave. */
export async function setFavorite(id: string, on: boolean) {
  const rec = shelf.records.find((r) => r.id === id);
  if (!rec) return;
  const next = { ...rec, favorite: on };
  try {
    await put(next, null);
  } catch {
    return;
  }
  shelf.records = sorted(shelf.records.map((r) => (r.id === id ? next : r)));
  // a cave on the server: the account's list follows, so the star shows on every device
  if (rec.roomId) setFavoriteRoom(rec.roomId, on);
}

/** Marks a cave on the server favourite or not, by its room (also for one this device does not keep yet). */
export function setFavoriteRoom(roomId: string, on: boolean) {
  const now = new Set(shelf.favoriteRooms);
  if (on) now.add(roomId);
  else now.delete(roomId);
  keepFavoriteRooms([...now]);
}

/** Keeps a summary for a record that has none (read once from its file, then remembered). */
export async function summaryOf(rec: ShelfRecord): Promise<CaveSummary | null> {
  if (rec.summary) return rec.summary;
  const text = await dxfOf(rec.id);
  const summary = text ? (isNative(text) ? engine.shelfSummarizeNative(text) : engine.shelfSummarize(text)) : null;
  if (summary) {
    const next = { ...rec, summary };
    try {
      await put(next, null);
    } catch {
      /* shown but not remembered */
    }
    shelf.records = sorted(shelf.records.map((r) => (r.id === rec.id ? next : r)));
  }
  return summary;
}

/**
 * The room ids of the caves on this shelf. A record kept before rooms has none written beside it: it is read from
 * the kept cave once and remembered (the engine must be loaded).
 */
export async function shelfRoomIds(): Promise<Set<string>> {
  const out = new Set<string>();
  const who = viewer;
  for (const rec of shelf.records) {
    let id = rec.roomId;
    if (id === undefined) {
      const text = await dxfOf(rec.id);
      id = text && isNative(text) ? engine.roomIdOfNative(text) : '';
      const next: ShelfRecord = { ...rec, roomId: id };
      if (id && !next.owner && who) next.owner = who; // a cave on the account, found out now: adopted as in loadShelf
      try {
        await put(next, null);
      } catch {
        /* read again next time */
      }
      shelf.records = shelf.records.map((r) => (r.id === rec.id ? next : r));
    }
    if (id) out.add(id);
  }
  return out;
}

let timer: ReturnType<typeof setTimeout> | undefined;

/** After an edit, stores the open cave once things have been quiet for a moment (call when `cave.version` changes). */
export function autosaveSoon() {
  if (!cave.hasCave || !(shelf.currentId || shelf.sample) || !unsaved()) return;
  clearTimeout(timer);
  timer = setTimeout(() => void storeOpenCave(), 1200);
}

/** Stores the open cave now (before the page closes or another cave opens). */
export async function flush() {
  clearTimeout(timer);
  if (cave.hasCave && (shelf.currentId || shelf.sample) && unsaved()) await storeOpenCave();
}

// Dev-only handle for tests and debugging in the browser console.
if (import.meta.env.DEV) (window as unknown as { __shelf: unknown }).__shelf = { shelf, loadShelf, storeOpenCave, changed };
