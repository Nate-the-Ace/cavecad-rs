// The Cave Shelf's store: the caves this browser keeps, each with the last summary of what is in it
// (so the shelf can list caves without reading them). A cave is kept as its cave file (the SQLite operation log,
// cavefile.ts), in IndexedDB on this machine; an open cave is saved back by itself a moment after every
// edit, so closing the page or refreshing loses nothing. The shelf itself is never uploaded (a cave's room on the
// server, with its locked copy, is room.svelte.ts; each record keeps that room's id so the shelf can tell which of
// the member's caves on the server this browser already has).
import { noNetwork } from './network';
import { cave, changed, markSaved, unsaved } from './cave.svelte';
import { FAULT_WHY, fault, readOnly } from './readonly';
import { carryOfOpenCave, checkSentence, fileCheck, openCaveLocked } from './openfile';
import { engine, loadBuildInfo, loadEngine, type CaveSummary } from './engine';
import { COPIES, noRoom, recheckDue, acquireCave, browserEnv, ensurePersistent, isQuotaError, isStale, replacedCopy, roomFor, type CaveLock, type Copy, type CopyStamps, type StorageState } from './storage-guard';
import { documentsFolderNative, folderExistsNative } from './desktop';
import { Keeper, movedWithApp } from './where';
import { zip, type ZipEntry } from './zip';
import { currentHome, folder, type Home } from './cavefolder.svelte';
import type { Dir } from './folder-handle';
import { idbPages } from './local-pages-idb';
import { forgetCavers, indexEntry, noteCavers } from './caver-index';
import { caveKeyOf, forgetRoot } from './local-pages';
import { chooseCaveRecord } from './handoff';
import { adopt, ownerForNew, visibleTo } from './shelf-owner';
import { pack, unpack } from './cavefile';
import { healedFile } from './cavedb';
import { refreshIdentity } from './identity';
import { drawable } from './shelf-view';
import { journalDrop, journalTail, type JournalKey } from './journal';
import { headOfOps, type CopyOf } from './bring-in';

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
  /** The `updated` of the copy the file check last looked at (absent: not checked yet; a save makes it unchecked again). */
  checked?: number;
  /** When that check ran (milliseconds since 1970): a cave left alone is checked again after `RECHECK_MS`. */
  checkedAt?: number;
  /**
   * What that check found wrong, if anything: `damaged` when the cave opens but some of its changes do not check out,
   * `unreadable` when no kept copy of it opens at all. The shelf marks the cave and offers to recover it (caves.ts).
   */
  damage?: { state: 'damaged' | 'unreadable'; found: string };
  /**
   * A cave recovered from a damaged one: the record it was recovered from (its other kept copies may hold changes this
   * one lost) and the room that cave had on the server (whose history may hold them too). Kept for the Repair window.
   */
  recoveredFrom?: { id: string; room: string; was?: RecoveryReport };
  /** How many damaged changes it still has set aside with nothing put back for them (the Repair window works on these). */
  openRepairs?: number;
  /** When the cave was first kept here (milliseconds since 1970; absent on records from before this was noted). */
  keptSince?: number;
  /**
   * When a copy of the cave last left the browser: a downloaded file, Save a copy, Back up all caves. Absent: never.
   * With no project folder and no server, that copy is all that survives the browser's data being cleared
   * (`outsideCopyNeeded`, storage-guard.ts).
   */
  copiedOutAt?: number;
  /**
   * This record is the damaged original of that cave, kept as a backup when Repair put the repaired cave in its place
   * (`takePlaceOf`). It is not listed on the shelf: the repaired cave's card shows it and can remove it.
   */
  backupOf?: string;
  /**
   * The `cave_id` written in the kept file (not always this record's id: a cave opened from a file keeps the file's id),
   * which a sync file from another device is matched by. Absent on records kept before sync files were matched: read
   * once from the file (`caveIdOf`).
   */
  caveId?: string;
  /** When the cave went to the shelf's Trash (ms since 1970; absent: not in the Trash). A cave in the Trash is not listed. */
  trashedAt?: number;
  /**
   * Set on YOUR cave right after another cave was brought into it (bring-in.svelte.ts), while nothing else changed since:
   * Undo bring-in puts the copy kept before it back. Dropped by the first save whose ops differ from `headAfter`.
   */
  bringInUndo?: BringInUndo;
  /**
   * This device's name for a cave a sync added beside a different cave of the same name (another cave id): it is shown as
   * `<base> (from <device>)` (`shownName` in bring-in.ts) while the cave itself keeps its own name, so nothing renamed
   * syncs to anyone. Kept across saves.
   */
  copyOf?: CopyOf;
}

/** What Undo bring-in needs (`ShelfRecord.bringInUndo`). */
export interface BringInUndo {
  /** The shelf id of their copy, now in the Trash. */
  copyId: string;
  /** Their cave's `cave_id` (its entry in the folded index). */
  theirCaveId: string;
  theirName: string;
  /** The name of the earlier copy kept before the bring-in: `Before bringing in <their name>`. */
  earlierCopy: string;
  /** `headOfOps` of your cave right after the bring-in was kept. */
  headAfter: string;
}

/** The caves the shelf lists: every record but the damaged originals kept as backups under a repaired cave, and the Trash. */
export const listed = (list: ShelfRecord[]): ShelfRecord[] => list.filter((r) => !r.backupOf && !r.trashedAt);

/** The caves in the shelf's Trash, newest first. */
export const trashed = (list: ShelfRecord[]): ShelfRecord[] => list.filter((r) => r.trashedAt).sort((a, b) => (b.trashedAt ?? 0) - (a.trashedAt ?? 0));

/** The damaged originals kept as backups under a cave. */
export const backupsOf = (id: string): ShelfRecord[] => shelf.records.filter((r) => r.backupOf === id);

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
  /** What the browser says about keeping this site's storage: persistent or not, and how much room. */
  storage: { persisted: null, quota: null, usage: null } as StorageState,
  /** The browser has no room left: autosave waits until the person frees space or saves a copy (see `retryStorage`). */
  full: false,
  /** The open cave is open in another tab, which writes it; this tab does not save it. */
  otherTab: false,
  /** This page is an older build than the server has now: reloading brings the latest. */
  stale: false,
  /** Set when the cave on screen was opened from the previous copy because the newest one was damaged. */
  usedPrevious: '',
  /** What the file check found in the cave on screen when it was opened (damaged or missing changes), or ''. */
  notice: '',
  /** A cave the shelf window should have picked the next time it looks (set by whoever just put it there). */
  select: '',
});

fileCheck.hear = (message) => {
  shelf.notice = message;
};

export function setStartup(on: boolean) {
  shelf.startup = on;
  try {
    localStorage.setItem(STARTUP_KEY, on ? '1' : '0');
  } catch {
    /* not remembered */
  }
}

let opened: Promise<IDBDatabase> | null = null;

/** The shelf's database: one connection for the page, opened on first use. */
function db(): Promise<IDBDatabase> {
  opened ??= new Promise<IDBDatabase>((resolve, reject) => {
    const r = indexedDB.open(DB, 3);
    r.onupgradeneeded = () => {
      const names = r.result.objectStoreNames;
      if (!names.contains('meta')) r.result.createObjectStore('meta', { keyPath: 'id' });
      if (!names.contains('dxf')) r.result.createObjectStore('dxf');
      if (!names.contains('homes')) r.result.createObjectStore('homes'); // a browser's folder handles, by record id
      if (!names.contains('journal')) r.result.createObjectStore('journal'); // each cave's newest changes, apart from its file (journal.ts)
    };
    r.onsuccess = () => {
      const d = r.result;
      // a newer CaveCAD in another tab wants to change the layout: let go, so it is not held up (the next use opens again)
      d.onversionchange = () => {
        d.close();
        opened = null;
      };
      d.onclose = () => (opened = null); // the browser closed it (storage cleared, disk trouble)
      resolve(d);
    };
    r.onerror = () => reject(r.error);
    // an older tab still holds the database open and will not let go: say so instead of waiting for ever
    r.onblocked = () => reject(new Error('another CaveCAD tab is holding the cave shelf; close the other tabs and reload'));
  }).catch((e) => {
    opened = null; // the next call tries again
    throw e;
  });
  return opened;
}

/** A read-write transaction that is on disk before it reports done, where the browser can promise that. */
function writing(d: IDBDatabase, stores: string[]): IDBTransaction {
  try {
    return d.transaction(stores, 'readwrite', { durability: 'strict' });
  } catch {
    return d.transaction(stores, 'readwrite'); // a browser that does not take the option
  }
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
  watchBuild();
  void refreshStorage();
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
  void checkShelf(); // damaged caves are marked on the shelf
  for (const f of loadedHooks) void f();
}

const loadedHooks: (() => Promise<void>)[] = [];
const forgetHooks: ((rec: ShelfRecord) => void)[] = [];
/** Runs `f` after every shelf load (the desktop app's Caves folder adds the caves found there: caves-folder.svelte.ts). */
export function onShelfLoaded(f: () => Promise<void>): void {
  if (!loadedHooks.includes(f)) loadedHooks.push(f);
}
/** Runs `f` with each cave removed from the shelf, before it goes. */
export function onForget(f: (rec: ShelfRecord) => void): void {
  if (!forgetHooks.includes(f)) forgetHooks.push(f);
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

/**
 * Earlier copies of a cave, so a bad write is never the only copy. A cave is saved a moment after every edit, so "the copy
 * before this save" would be seconds old and gone two saves after anything went wrong. Instead two older copies are kept
 * and they move at most once in `GENERATION_MS` (storage-guard.ts): `@prev` is the cave as it was at the last move, `@old` as it was at the
 * move before. After a bad save there is always a copy at least that old to open.
 */
const copyKey = (id: string, copy: Copy): string => `${id}@${copy}`;
const movedKey = (id: string): string => `${id}@moved`;
const stampsKey = (id: string): string => `${id}@stamps`;
/** The copy kept just before another cave was brought in (beside the timed copies, never in their place): until the next bring-in or Undo. */
const beforeBringInKey = (id: string): string => `${id}@bringin`;
/** Every key a cave has in the store of kept files: its newest save, its earlier copies and their times. */
const fileKeys = (id: string): string[] => [id, ...COPIES.map((c) => copyKey(id, c)), movedKey(id), stampsKey(id), beforeBringInKey(id)];

/**
 * Writes a record and, with `dxf`, the cave's newest save. `sound` says whether the save being replaced was read and
 * checked just now (storeNow does): a sound one moves down as an earlier copy when one is due, and once a day, a week and
 * a month it is kept longer; a damaged one never moves down, so it cannot push a good copy out (`replacedCopy`).
 */
async function put(rec: ShelfRecord, dxf: string | Uint8Array | null, sound = true) {
  const d = await db();
  const tx = writing(d, ['meta', 'dxf']);
  tx.objectStore('meta').put(JSON.parse(JSON.stringify(rec)));
  if (dxf !== null) {
    const store = tx.objectStore('dxf');
    // the copies move down and the new one goes in, in this one transaction: all or nothing
    const had = store.get(rec.id);
    const prev = store.get(copyKey(rec.id, 'prev'));
    const day = store.get(copyKey(rec.id, 'day'));
    const week = store.get(copyKey(rec.id, 'week'));
    const moved = store.get(movedKey(rec.id));
    const stamped = store.get(stampsKey(rec.id));
    stamped.onsuccess = () => {
      const now = Date.now();
      const file = (r: IDBRequest): Uint8Array | null => (r.result instanceof Uint8Array ? r.result : null);
      const stamps: CopyStamps = stamped.result && typeof stamped.result === 'object' ? { ...(stamped.result as CopyStamps) } : {};
      const was = file(had);
      if (was) {
        const what = replacedCopy(sound, moved.result, stamps, now);
        if (what.moves) {
          if (file(prev)) store.put(file(prev), copyKey(rec.id, 'old'));
          store.put(was, copyKey(rec.id, 'prev'));
          store.put(now, movedKey(rec.id));
          // the long copies, oldest first, so each gives its place up before it is written over
          if (what.long.month && file(week)) {
            store.put(file(week), copyKey(rec.id, 'month'));
            stamps.month = now;
          }
          if (what.long.week && file(day)) {
            store.put(file(day), copyKey(rec.id, 'week'));
            stamps.week = now;
          }
          if (what.long.day) {
            store.put(was, copyKey(rec.id, 'day'));
            stamps.day = now;
          }
        }
        if (what.setAside) {
          store.put(was, copyKey(rec.id, 'hurt'));
          stamps.hurt = now;
        }
        if (what.moves || what.setAside) store.put(stamps, stampsKey(rec.id));
      }
      store.put(dxf, rec.id);
    };
  }
  await done(tx);
}

/** The DXF text of a kept cave. */
/** True for a cave kept in CaveCAD's own format (JSON ops); older records are DXF text. */
export const isNative = (text: string): boolean => text.trimStart().startsWith('[');

/** The kept file's bytes (the cave file), or null; only for a cave on this person's shelf. `copy`: an earlier copy instead of the newest save. */
export async function keptBytes(id: string, copy: Copy | 'newest' = 'newest'): Promise<Uint8Array | null> {
  if (!shelf.records.some((r) => r.id === id)) return null;
  try {
    const d = await db();
    const kept = await new Promise<unknown>((resolve) => {
      const r = d.transaction('dxf').objectStore('dxf').get(copy === 'newest' ? id : copyKey(id, copy));
      r.onsuccess = () => resolve(r.result ?? null);
      r.onerror = () => resolve(null);
    });
    return kept instanceof Uint8Array ? kept : null; // a cave kept as text by an earlier test version is not read any more
  } catch {
    return null;
  }
}

/** What a recovery found and did, in numbers: said at the top of the Repair window. */
export interface RecoveryReport {
  /** The file would not open as a database: its changes were read off its pages. */
  pieced: boolean;
  /** Changes that checked out and are in the recovered cave. */
  kept: number;
  /** Changes whose content no longer matched their hash: set aside for repair. */
  damaged: number;
  /** Changes the file no longer had at all. */
  missing: number;
  /** Damaged or missing changes Repair has put back exactly since: found whole in another copy. */
  fromCopy?: number;
  /** And those found again by their hash. */
  byHash?: number;
  /** Of `fromCopy`, the ones that came from the change journal (made after every kept copy). */
  fromJournal?: number;
  /** Nothing could be read from the newest save: the cave was rebuilt from an earlier copy. */
  fromEarlier?: boolean;
  /** Lost values the person has typed in again since. */
  typed?: number;
  /**
   * Set when the cave was put back to before the damage instead: how many sound later changes were given up for it
   * (the damaged and missing ones are given up too).
   */
  wentBack?: number;
}

/**
 * A cave's newest save (or, with `copy`, one of its earlier copies), mended when it has damage its own self-repair
 * trailer can rebuild (crates/cave-shield): the whole file is then written back in its place, so the damage does not
 * stay and grow. Nothing else about the cave changes (not its other copies, not its record). Null when nothing is kept.
 */
async function keptWhole(id: string, copy: Copy | 'newest' = 'newest'): Promise<Uint8Array | null> {
  const bytes = await keptBytes(id, copy);
  if (!bytes) return null;
  const healed = healedFile(bytes);
  if (!healed) return bytes;
  try {
    const key = copy === 'newest' ? id : copyKey(id, copy);
    const d = await db();
    const tx = writing(d, ['dxf']);
    const store = tx.objectStore('dxf');
    // only over the very bytes that were read: a save made meanwhile is left alone
    const now = store.get(key);
    now.onsuccess = () => {
      const kept = now.result;
      if (kept instanceof Uint8Array && kept.length === bytes.length && kept.every((b, i) => b === bytes[i])) store.put(healed, key);
    };
    await done(tx);
    const name = shelf.records.find((r) => r.id === id)?.name ?? 'A cave';
    engine.log('info', 'file', `${name}: ${copy === 'newest' ? 'its saved file' : 'an earlier copy kept of it'} had damage and repaired itself. Nothing was lost.`);
  } catch {
    /* it is mended again the next time it is read */
  }
  return healed;
}

/**
 * Reads every earlier copy kept of a cave and writes back any that had to repair itself. The copies are only read when
 * something has gone wrong with the newest save, which may be months after they were written: damage in a file at
 * rest grows, and one found while it is still small enough to rebuild is one that is whole when it is needed.
 */
async function healCopies(id: string): Promise<void> {
  for (const copy of COPIES) {
    if (copy !== 'hurt') await keptWhole(id, copy).catch(() => null); // (the one set aside as damaged stays as it is)
  }
}

/** A kept cave's file as read: its tables, which cave it says it is, and its database when a save must add to it (cavedb.ts). */
export interface KeptImage {
  image: string;
  caveId: string;
  carry: Uint8Array | null;
  /** Said when this is an earlier copy, opened because the newest could not be read. */
  note?: string;
  /** Set when this is not the newest save but an earlier copy (the newest could not be read). */
  earlier?: Copy;
}

/**
 * A kept cave's file tables as the engine takes them (`engine.syncLoadImage`), or why not. When the newest copy cannot be
 * read, the previous one is used and `shelf.usedPrevious` says so. A file check that finds damaged changes is reported
 * (`quiet` false), and the cave still opens: the person decides what to do about it.
 */
export async function imageOf(id: string, quiet = false): Promise<KeptImage | { error: string } | null> {
  const bytes = await keptWhole(id);
  if (!bytes) return null;
  const tryRead = async (b: Uint8Array): Promise<KeptImage | { error: string }> => {
    try {
      const bundle = await unpack(b);
      if (!bundle) return { error: 'This kept cave is not a CaveCAD file.' };
      return 'error' in bundle ? bundle : { image: bundle.image, caveId: bundle.caveId, carry: bundle.carry };
    } catch (e) {
      return { error: e instanceof Error ? e.message : String(e) };
    }
  };
  if (!quiet) shelf.usedPrevious = '';
  const got = await tryRead(bytes);
  if (!('error' in got)) return got;
  // the earlier copies, nearest first (never the one set aside as damaged)
  for (const earlier of COPIES.filter((c) => c !== 'hurt')) {
    const before = await keptBytes(id, earlier);
    const prev = before ? await tryRead(before) : null;
    if (prev && 'image' in prev) {
      if (!quiet) {
        shelf.usedPrevious = 'The newest save of this cave is damaged, so an earlier copy was opened. Changes made after that copy may be missing: press Repair on this cave in the Cave Shelf.';
        return { ...prev, note: shelf.usedPrevious, earlier };
      }
      return { ...prev, earlier };
    }
  }
  return got;
}

/**
 * Runs the file check on a kept cave and remembers on its record what it found, so the Cave Shelf can mark a damaged cave
 * without opening it. The newest copy is what is checked; a cave whose newest copy does not open but an earlier one does
 * is `damaged` (opening it falls back to that copy), and one with no copy that opens is `unreadable`.
 */
export async function checkKept(id: string): Promise<ShelfRecord['damage'] | undefined> {
  const rec = shelf.records.find((r) => r.id === id);
  if (!rec) return undefined;
  let damage: ShelfRecord['damage'];
  try {
    await loadEngine();
    const bytes = await keptWhole(id);
    if (!bytes) return undefined; // nothing kept under it (a record of another kind): nothing to say
    const newest = await unpack(bytes).catch((e) => ({ error: e instanceof Error ? e.message : String(e) }));
    if (newest && !('error' in newest)) {
      const found = checkSentence(newest.image);
      if (found) damage = { state: 'damaged', found };
    } else {
      const why = newest ? newest.error : 'it is not a CaveCAD file';
      const fallback = await imageOf(id, true);
      damage = fallback && 'image' in fallback ? { state: 'damaged', found: `The newest copy of this cave cannot be read (${why}). An earlier copy still opens.` } : { state: 'unreadable', found: why };
    }
  } catch {
    return rec.damage; // the check itself could not run (no engine yet): say nothing new
  }
  // the earlier copies, once a week (not after every save: they have not changed since they were last read)
  if (recheckDue(rec.checkedAt, Date.now())) await healCopies(id);
  const now = shelf.records.find((r) => r.id === id);
  if (!now || now.updated !== rec.updated) return damage; // saved again meanwhile: that copy is checked next time
  const next: ShelfRecord = { ...now, checked: now.updated, checkedAt: Date.now() };
  if (damage) next.damage = damage;
  else delete next.damage;
  await put(next, null).catch(() => {});
  shelf.records = shelf.records.map((r) => (r.id === id ? next : r));
  if (held?.id === id) held = next;
  return damage;
}

let checking = false;

/** Checks every kept cave that has not been checked since it was last saved (one at a time, in the background). */
export async function checkShelf(): Promise<void> {
  if (checking) return;
  checking = true;
  try {
    for (const rec of [...shelf.records]) {
      // (a cave that has not been saved since is still checked again now and then: a disk can damage a file at rest)
      if (rec.checked === rec.updated && !recheckDue(rec.checkedAt, Date.now())) continue;
      if (rec.id === shelf.currentId && unsaved()) continue; // about to be saved again
      await checkKept(rec.id);
    }
  } finally {
    checking = false;
  }
}

/** A kept cave's ops as JSON text (what summaries read), or null. */
export async function dxfOf(id: string): Promise<string | null> {
  const r = await imageOf(id, true);
  return r && 'image' in r ? engine.imageOps(r.image) : null;
}

const newId = () => (typeof crypto !== 'undefined' && 'randomUUID' in crypto ? crypto.randomUUID() : `c${Date.now()}${Math.random().toString(36).slice(2)}`);

/** Where the cave about to be stored for the first time was recovered from (caves.ts sets it; named by `docSerial`). */
let nextOrigin: { serial: number; from: { id: string; room: string; was?: RecoveryReport } } | null = null;

/** Says that the cave open now (a recovered copy, not stored yet) was recovered from that record and room. */
export function recoveredFrom(from: { id: string; room: string; was?: RecoveryReport }): void {
  nextOrigin = { serial: engine.docSerial(), from };
}

/**
 * Keeps a cave on the shelf from its file's bytes alone, without opening it: `copies` are the saves to keep, oldest first
 * (the last is the newest copy, the one before it becomes the copy kept before). For a cave made as bytes, not edited
 * here: the practice cave that is damaged on purpose. Returns the new record's id.
 */
export async function keepCopies(name: string, summary: CaveSummary | null, copies: Uint8Array[]): Promise<string> {
  const rec: ShelfRecord = { id: newId(), name, source: '', favorite: false, updated: Date.now(), summary, roomId: '' };
  const owner = ownerForNew(viewer, 'local');
  if (owner) rec.owner = owner;
  for (const bytes of copies) await put(rec, bytes);
  shelf.records = sorted([...shelf.records.filter((r) => r.id !== rec.id), rec]);
  return rec.id;
}

/**
 * Keeps a cave found in the desktop app's Caves folder on the shelf, with that folder as its home (caves-folder.svelte.ts).
 * Its room, if it has one, is read from the file the first time it is needed (`roomId` absent). Returns the new record's id.
 */
export async function keepFromFolder(name: string, bytes: Uint8Array, home: { path: string; file: string }): Promise<string> {
  const rec: ShelfRecord = { id: newId(), name, source: home.file, favorite: false, updated: Date.now(), summary: null, home: { label: home.path, file: home.file, path: home.path }, keptSince: Date.now() };
  const owner = ownerForNew(viewer, 'local');
  if (owner) rec.owner = owner;
  await put(rec, bytes);
  shelf.records = sorted([...shelf.records.filter((r) => r.id !== rec.id), rec]);
  return rec.id;
}

/** Adds to what the open cave's record says its repair did (kept with the cave at its next save). */
export function noteRepaired(fromCopy: number, byHash: number, fromJournal = 0, typed = 0): void {
  shelf.records = shelf.records.map((r) => {
    if (r.id !== shelf.currentId || !r.recoveredFrom?.was) return r;
    const was = r.recoveredFrom.was;
    return { ...r, recoveredFrom: { ...r.recoveredFrom, was: { ...was, fromCopy: (was.fromCopy ?? 0) + fromCopy, byHash: (was.byHash ?? 0) + byHash, fromJournal: (was.fromJournal ?? 0) + fromJournal, typed: (was.typed ?? 0) + typed } } };
  });
}

/**
 * Puts a repaired cave in the place of the cave it was repaired from. `temp` is the record the repaired cave was first
 * kept under; `target` is the cave whose place it takes: it keeps its id (so its spot, star, folder and scan pages), and
 * holds the repaired file from now on. When `target` is the damaged original, its kept copies move to a new record marked
 * as its backup (not listed; Repair looks in them, and the cave's card can remove it). When `target` is itself a repaired
 * cave being replaced (going back to before the damage), `backup` names the backup it already has, which stays.
 *
 * Everything moves in one transaction: either the repaired cave is in place and the original is its backup, or nothing
 * changed. False when it could not be done (both caves are then still on the shelf as they were).
 *
 * It takes its turn among the saves: a save of the open cave that was under way when this was asked for finishes first
 * (it would otherwise write the record this removes back again), and the next one finds the cave in its new place.
 */
export function takePlaceOf(target: string, temp: string, backup = ''): Promise<boolean> {
  const run = saving.then(() => takePlaceNow(target, temp, backup)).catch(() => false);
  saving = run;
  return run;
}

async function takePlaceNow(target: string, temp: string, backup: string): Promise<boolean> {
  const t = shelf.records.find((r) => r.id === target);
  const n = shelf.records.find((r) => r.id === temp);
  if (!t || !n || target === temp || !n.recoveredFrom) return false;
  const keys = fileKeys;
  const kept: ShelfRecord | null = backup
    ? null
    : { id: newId(), name: t.name, source: '', favorite: false, updated: t.updated, summary: t.summary, roomId: '', ...(t.owner ? { owner: t.owner } : {}), ...(t.checked ? { checked: t.checked } : {}), ...(t.damage ? { damage: t.damage } : {}), backupOf: target };
  const next: ShelfRecord = { ...t, name: n.name, summary: n.summary, updated: n.updated, roomId: n.roomId, recoveredFrom: { ...n.recoveredFrom, id: kept?.id ?? backup } };
  delete next.damage;
  delete next.checked;
  delete next.openRepairs;
  if (n.openRepairs) next.openRepairs = n.openRepairs;
  try {
    const d = await db();
    const tx = writing(d, ['meta', 'dxf']);
    const store = tx.objectStore('dxf');
    const meta = tx.objectStore('meta');
    const had = keys(target).map((k) => store.get(k));
    const fresh = store.get(temp);
    fresh.onsuccess = () => {
      if (!(fresh.result instanceof Uint8Array)) {
        tx.abort(); // the repaired cave is not there to move: nothing is touched
        return;
      }
      if (kept) {
        keys(kept.id).forEach((k, i) => {
          if (had[i].result !== undefined) store.put(had[i].result, k);
        });
        meta.put(JSON.parse(JSON.stringify(kept)));
      }
      for (const k of keys(target)) store.delete(k);
      store.put(fresh.result, target);
      for (const k of keys(temp)) store.delete(k);
      meta.put(JSON.parse(JSON.stringify(next)));
      meta.delete(temp);
    };
    await done(tx);
  } catch {
    return false;
  }
  if (shelf.currentId === temp) shelf.currentId = target;
  shelf.records = sorted([...shelf.records.filter((r) => r.id !== target && r.id !== temp), next, ...(kept ? [kept] : [])]);
  // (the journal of the cave whose place was taken stays: its changes are this cave's, and Repair looks there)
  await journalForget(temp);
  return true;
}

const journalRange = (id: string): IDBKeyRange => IDBKeyRange.bound([id, 0], [id, Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER]);

/** The keys of a cave's journal entries, oldest first. */
async function journalKeys(id: string): Promise<JournalKey[]> {
  const d = await db();
  return new Promise<JournalKey[]>((resolve) => {
    const r = d.transaction('journal').objectStore('journal').getAllKeys(journalRange(id));
    r.onsuccess = () => resolve((r.result as unknown as JournalKey[]).filter((k) => Array.isArray(k) && k.length === 4));
    r.onerror = () => resolve([]);
  });
}

/**
 * Writes the changes a save added into the cave's journal (journal.ts): a record of its own, in a transaction of its
 * own, after the save itself. It never fails a save: a journal that cannot be written is only a net that is not there.
 */
async function journalAppend(id: string, image: string): Promise<void> {
  try {
    const keys = await journalKeys(id);
    const last = keys[keys.length - 1];
    const tail = journalTail(image, last ? last[2] : null);
    if (!tail) return;
    const key: JournalKey = [id, (last ? last[1] : 0) + 1, tail.to, tail.count];
    const d = await db();
    const tx = d.transaction('journal', 'readwrite');
    const store = tx.objectStore('journal');
    store.put(tail.image, key);
    for (const old of journalDrop([...keys, key])) store.delete(old);
    await done(tx);
  } catch {
    /* no journal this time */
  }
}

/** A cave's journal entries as small cave images, oldest first; only for a cave on this person's shelf. */
export async function journalImages(id: string): Promise<string[]> {
  if (!shelf.records.some((r) => r.id === id)) return [];
  try {
    const d = await db();
    return await new Promise<string[]>((resolve) => {
      const r = d.transaction('journal').objectStore('journal').getAll(journalRange(id));
      r.onsuccess = () => resolve((r.result as unknown[]).filter((v): v is string => typeof v === 'string'));
      r.onerror = () => resolve([]);
    });
  } catch {
    return [];
  }
}

async function journalForget(id: string): Promise<void> {
  try {
    const d = await db();
    const tx = d.transaction('journal', 'readwrite');
    tx.objectStore('journal').delete(journalRange(id));
    await done(tx);
  } catch {
    /* nothing kept */
  }
}

/** The save now on its way (or the last one): saves run one at a time, in the order they were asked for. */
let saving: Promise<unknown> = Promise.resolve();

/**
 * Stores the open cave on the shelf (a new record when it has none yet). Returns false (with
 * `shelf.problem` saying why) when the browser would not keep it.
 *
 * Saves never overlap, and each is for the cave that was open when it was asked for: if another cave has been opened by
 * the time its turn comes (or while it waits on the browser), it stops before touching the engine again, so one cave is
 * never merged into, or written over, another.
 */
export function storeOpenCave(source = ''): Promise<boolean> {
  let serial: number;
  try {
    serial = engine.docSerial();
  } catch {
    return Promise.resolve(false); // the engine is not loaded: there is no cave
  }
  const run = saving.then(() => storeNow(source, serial)).catch((e) => {
    // nothing here may fail silently: the person is told the cave was not kept
    shelf.problem = fault.message ? FAULT_WHY : `The cave could not be saved (${e instanceof Error ? e.message : String(e)}). Save a file to be safe.`;
    return false;
  });
  saving = run;
  return run;
}

async function storeNow(source: string, serial: number): Promise<boolean> {
  /** Another cave is open now than the one this save is for. */
  const moved = () => engine.docSerial() !== serial;
  if (moved()) return false;
  if (fault.message) {
    shelf.problem = FAULT_WHY; // the engine stopped: what it holds is not written over the last good save
    return false;
  }
  if (readOnly.on) return false; // a locked cave (the offline pass is too old) is not changed here
  if (openCaveLocked()) return false; // a file only a newer CaveCAD may write is never saved over
  const summary = engine.shelfSummary();
  if (!summary) return false;
  // `shelf.records` is only what this person may see: a record kept for someone else is never found, written or merged into
  const visible = shelf.currentId ? shelf.records.find((r) => r.id === shelf.currentId) : undefined;
  // the cave on screen belongs to someone no longer signed in (the sign-in ran out): it keeps being saved into its own
  // record (no edit is lost, nothing is copied onto this person's shelf), which the list does not show
  const current = visible ?? (shelf.currentId && held?.id === shelf.currentId ? held : undefined);
  if (shelf.currentId && !current) return false;
  const roomId = engine.roomId();
  const home = currentHome();
  const sample = shelf.sample;
  const carry = carryOfOpenCave();
  let existing = current ?? (source ? shelf.records.find((r) => r.source === source) : undefined);
  // What that record holds now. It is this cave's earlier copy only when the two files name the same cave: a file name says
  // nothing (two caves' files can share one, and a survey imported again is a new cave each time).
  let stored = existing ? await imageOf(existing.id, true) : null;
  if (moved()) return false;
  const ours = engine.caveId();
  const sameCave = !!stored && 'image' in stored && !!ours && stored.caveId === ours;
  if (existing && !current && !sameCave) {
    existing = undefined; // a record found only by its file name, holding another cave: this one gets its own record
    stored = null;
  }
  keepLastCave(roomId); // the Cave Shelf starts on it next time, on every device of this account
  // a free cave that goes onto the signed-in member's account is theirs from now on (as adopt() would do)
  const owner = existing ? existing.owner || (roomId ? viewer : '') : ownerForNew(viewer, roomId ? 'room' : 'local');
  const rec: ShelfRecord = {
    id: existing?.id ?? newId(),
    name: summary.name,
    source: existing?.source || source,
    // a cave first kept here from the server takes its star from the account's list
    favorite: existing?.favorite ?? (!!roomId && shelf.favoriteRooms.includes(roomId)),
    updated: Date.now(),
    summary,
    roomId,
  };
  if (owner) rec.owner = owner;
  if (existing?.keptSince) rec.keptSince = existing.keptSince;
  else if (!existing) rec.keptSince = rec.updated;
  if (existing?.copiedOutAt) rec.copiedOutAt = existing.copiedOutAt;
  if (existing?.trashedAt) rec.trashedAt = existing.trashedAt;
  if (existing?.copyOf) rec.copyOf = existing.copyOf;
  const origin = existing?.recoveredFrom ?? (nextOrigin?.serial === serial ? nextOrigin.from : undefined);
  if (origin) rec.recoveredFrom = origin;
  const openRepairs = engine.repairOpen();
  if (openRepairs) rec.openRepairs = openRepairs;
  if (home) rec.home = { label: home.label, file: home.file, ...(home.kind === 'path' ? { path: home.path } : {}) };
  else if (existing?.home) rec.home = existing.home; // a folder not found today is still the cave's folder
  // One tab writes a cave: another tab with it open holds the lock, and this one leaves it alone.
  if (!(await holdCave(rec.id))) {
    if (!moved()) {
      shelf.otherTab = true;
      shelf.problem = OTHER_TAB;
      // keep trying: when the other tab closes or lets the cave go, this one saves what it holds
      clearTimeout(lockRetry);
      lockRetry = setTimeout(() => shelf.otherTab && unsaved() && void storeOpenCave(), 5000);
    }
    return false;
  }
  if (moved()) return false;
  shelf.otherTab = false;
  // What is written is the cave as it is now; an edit made while the browser stores it (the room id arriving, say)
  // stays unsaved and is kept by the next autosave.
  let at = 0;
  try {
    // Edits made elsewhere since this copy was opened (another tab that got in anyway, an earlier session) are merged in
    // before writing: operations commute, so neither copy's work is lost. Only ever a copy of this same cave.
    if (sameCave && stored && 'image' in stored) {
      const added = engine.mergeImage(stored.image);
      if (added) {
        engine.log('info', 'file', `${added} change${added === 1 ? '' : 's'} made elsewhere to this cave ${added === 1 ? 'was' : 'were'} merged in.`);
        changed();
      }
    }
    at = engine.revision();
    // the cave as its own file (the operation log in SQLite): nothing lost on the way in or out
    refreshIdentity();
    const image = engine.fileImage(rec.id, rec.name, `cavecad-rs ${engine.version()}`);
    if (image.startsWith('error:')) throw new Error(image);
    // read with the image: from here on another cave may be opened while this one is stored
    const cavers = engine.caverList();
    const caveId = engine.caveId(); // written by the image above at the latest
    if (caveId) rec.caveId = caveId; // what a sync file from another device finds this cave by (handoff-flow.ts)
    // Undo bring-in is offered only while nothing else changed since: the first save with other ops drops it
    if (existing?.bringInUndo && (await headOfImage(image)) === existing.bringInUndo.headAfter) rec.bringInUndo = existing.bringInUndo;
    // From here on the save works from what it has in hand (the image), so it is finished even if another cave is opened
    // meanwhile: that cave's own save comes after it.
    const bytes = await pack({ name: rec.name, image, carry });
    if (!warnedLow && roomFor(shelf.storage, bytes.length * 3) === 'low') {
      warnedLow = true;
      engine.log('warn', 'file', `${Keeper()} is nearly out of room for saved caves. Save a copy of your caves to files soon (Back up all caves).`);
    }
    // The save this one replaces moves down as an earlier copy only when it was read whole just now and its changes
    // check out. A damaged one never pushes a good copy out.
    const sound = !!stored && 'image' in stored && !stored.earlier && !checkSentence(stored.image);
    await put(rec, bytes, !existing || sound);
    await journalAppend(rec.id, image);
    // the device-wide caver index (lib/caver-index.ts): what other caves' team fields suggest from this one
    void noteCavers(indexEntry(rec.id, rec.name, cavers)).catch(() => {});
    if (home?.kind === 'handle') await putHandle(rec.id, home.handle);
  } catch (e) {
    if (fault.message) shelf.problem = FAULT_WHY;
    else if (isQuotaError(e)) {
      shelf.full = true; // the cave stays in memory; autosave waits until there is room (retryStorage)
      shelf.problem = noRoom();
    } else {
      shelf.problem = `${Keeper()} would not keep the cave (storage is blocked). Save a file to be safe.`;
      engine.log('error', 'file', `The cave was not kept: ${e instanceof Error ? e.message : String(e)}`);
    }
    return false;
  }
  shelf.full = false;
  void refreshStorage();
  const others = shelf.records.filter((r) => r.id !== rec.id);
  shelf.records = sorted(visibleTo(rec, viewer) ? [...others, rec] : others); // the person may have changed meanwhile
  if (held?.id === rec.id) held = rec;
  if (moved()) return true; // kept; what is on screen now is another cave, with its own record and its own folder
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
    if (moved()) return true;
  }
  shelf.problem = '';
  // a changed sample is now the person's own copy on the shelf; the sample itself stays as it was
  if (sample && !existing) {
    engine.log('info', 'file', `Your changes to the sample are kept as your own copy: ${rec.name}`);
    // their own cave now: a member's goes to the server like any other (lib/room.svelte.ts; loaded this way because it reads this file)
    void import('./room.svelte').then((m) => m.sampleIsNowOwn()).catch(() => {});
  }
  shelf.sample = '';
  shelf.currentId = rec.id;
  shelf.storedAt = rec.updated;
  markSaved(at);
  return true;
}

const OTHER_TAB = 'This cave is open in another tab of CaveCAD, which keeps it saved. Changes made in this tab are NOT saved while that tab has it. Close the other tab and this one saves by itself; do not reload this tab before it has.';
let lockRetry: ReturnType<typeof setTimeout> | undefined;

/** Lets go of this tab's right to write the cave it last saved (the cave was closed or another was opened), so another tab can save it. */
export function releaseCave(): void {
  clearTimeout(lockRetry);
  if (lock?.lock.held) lock.lock.release();
  lock = null;
  shelf.otherTab = false;
}
let warnedLow = false;
let askedPersistent = false;
let lock: { id: string; lock: CaveLock } | null = null;

/** Takes this tab's right to write cave `id` (and lets go of the one it had). False when another tab holds it. */
async function holdCave(id: string): Promise<boolean> {
  if (lock?.id === id) return true;
  const next = await acquireCave(browserEnv(), id);
  if (!next.held) return false;
  if (lock?.lock.held) lock.lock.release();
  lock = { id, lock: next };
  return true;
}

/** Asks the browser to keep this site's storage (once) and reads how much room there is. */
async function refreshStorage(): Promise<void> {
  const env = browserEnv();
  const state = askedPersistent ? await ensurePersistent({ storage: { estimate: env.storage?.estimate?.bind(env.storage), persisted: env.storage?.persisted?.bind(env.storage) } }) : await ensurePersistent(env);
  askedPersistent = true;
  shelf.storage = state;
}

/** After a full-storage error: tries the save again (the person freed space, or saved a copy). */
export async function retryStorage(): Promise<boolean> {
  shelf.full = false;
  shelf.problem = '';
  const ok = await storeOpenCave();
  if (!ok && !shelf.full && !shelf.problem) shelf.problem = 'The cave could not be saved yet.';
  return ok;
}

/** Notes that a copy of these caves has just left the browser (a download, Save a copy, a backup of all). */
export async function noteCopiedOut(ids: string[]): Promise<void> {
  const now = Date.now();
  for (const id of ids) {
    const rec = shelf.records.find((r) => r.id === id);
    if (!rec) continue;
    const next: ShelfRecord = { ...rec, copiedOutAt: now };
    try {
      await put(next, null);
    } catch {
      continue; // not noted: the reminder comes again, which is the safe way to be wrong
    }
    shelf.records = shelf.records.map((r) => (r.id === id ? next : r));
    if (held?.id === id) held = next;
  }
}

/** Every kept cave as one zip of `.cavecad` files: a backup to keep somewhere else. Returns the bytes and how many caves. */
export async function backupAll(): Promise<{ bytes: Uint8Array; count: number }> {
  const entries: ZipEntry[] = [];
  const used = new Set<string>();
  for (const rec of shelf.records) {
    const data = await keptBytes(rec.id);
    if (!data) continue;
    let name = `${rec.name.replace(/[\\/:*?"<>|]+/g, ' ').trim() || 'cave'}`;
    for (let n = 2; used.has(name.toLowerCase()); n++) name = `${name.replace(/ \(\d+\)$/, '')} (${n})`;
    used.add(name.toLowerCase());
    entries.push({ name: `${name}.cavecad`, data });
  }
  return { bytes: zip(entries), count: entries.length };
}

let loadedBuild: { git?: string | null; builtAt?: string | null } | null | undefined;
let stalePoll = false;

/** Notices when this page is an older build than the server has (a tab left open over a deploy): `shelf.stale`. */
export async function checkBuild(): Promise<void> {
  const now = await loadBuildInfo();
  if (loadedBuild === undefined) loadedBuild = now;
  shelf.stale = isStale(loadedBuild ?? null, now);
}

/** Starts checking for a newer build every five minutes and when the tab comes back into view. */
export function watchBuild(): void {
  if (stalePoll || typeof window === 'undefined') return;
  stalePoll = true;
  void checkBuild();
  // (not with no network at all, such as Airplane Mode in a cave: nothing could arrive)
  setInterval(() => !noNetwork() && void checkBuild(), 5 * 60 * 1000);
  document.addEventListener('visibilitychange', () => document.visibilityState === 'visible' && !noNetwork() && void checkBuild());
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
  if (h.path) {
    // the app was installed again: its folders came along, but under a new path
    if (h.path.includes('/Containers/Data/Application/')) {
      const label = h.path.split('/Documents/')[1] || h.label; // what the Files app shows, not the container's path
      const docs = await documentsFolderNative().catch(() => null);
      const now = docs && movedWithApp(h.path, docs);
      if (now && (await folderExistsNative(now).catch(() => false))) return { kind: 'path', path: now, file: h.file, label };
      return { kind: 'path', path: h.path, file: h.file, label };
    }
    return { kind: 'path', path: h.path, file: h.file, label: h.label };
  }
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
  for (const f of forgetHooks) f(rec);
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
    for (const k of fileKeys(id)) tx.objectStore('dxf').delete(k);
    tx.objectStore('homes').delete(id); // the folder on disk is untouched
    await done(tx);
  } catch {
    /* nothing to forget */
  }
  await journalForget(id);
  await forgetCavers(id).catch(() => {}); // its names leave the caver index too
  await idbPages.clearCave(id).catch(() => {}); // the scan pages kept with it in this browser go too
  if (shelf.currentId === id) shelf.currentId = '';
  shelf.records = shelf.records.filter((r) => r.id !== id);
  // the damaged originals kept under it as backups go with it (they are listed nowhere else)
  for (const b of shelf.records.filter((r) => r.backupOf === id)) await forgetCave(b.id);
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
 * Works out the summaries kept before the shelf had pictures again, one cave at a time, so each shows its own. A cave
 * that was saved, or taken off the shelf, while its file was read is left as it now is.
 */
export async function redrawSummaries(still: () => boolean): Promise<void> {
  for (const old of listed(shelf.records)) {
    if (!still()) return;
    if (old.damage || (old.summary && (old.summary.empty || drawable(old.summary)))) continue;
    const text = await dxfOf(old.id).catch(() => null);
    const summary = text ? (isNative(text) ? engine.shelfSummarizeNative(text) : engine.shelfSummarize(text)) : null;
    const rec = shelf.records.find((r) => r.id === old.id);
    if (!summary || !rec || rec.updated !== old.updated) continue;
    const next = { ...rec, summary };
    await put(next, null).catch(() => {}); // shown, if not remembered
    shelf.records = shelf.records.map((r) => (r.id === rec.id ? next : r));
  }
}

/**
 * The `cave_id` written in a kept cave's file. A record kept before cave ids were noted is read once from its file and
 * remembered. '' when the file cannot be read (it is tried again next time).
 */
export async function caveIdOf(rec: ShelfRecord): Promise<string> {
  if (rec.caveId !== undefined) return rec.caveId;
  const got = await imageOf(rec.id, true);
  if (!got || !('image' in got)) return '';
  const id = got.caveId;
  const next: ShelfRecord = { ...rec, caveId: id };
  try {
    await put(next, null);
  } catch {
    /* read again next time */
  }
  shelf.records = shelf.records.map((r) => (r.id === rec.id ? next : r));
  return id;
}

/**
 * The kept cave whose file is cave `caveId` (only caves this person may see), or null. Backups are never it; when
 * several listed caves share the id, the open one, else the newest.
 */
export async function shelfCaveWithId(caveId: string): Promise<ShelfRecord | null> {
  if (!caveId) return null;
  const ids = new Map<string, string>();
  for (const rec of listed([...shelf.records])) ids.set(rec.id, await caveIdOf(rec));
  const now = listed(shelf.records).filter((r) => ids.has(r.id)); // read again: caveIdOf may have updated records
  return chooseCaveRecord(now, (r) => ids.get(r.id) ?? '', caveId, shelf.currentId);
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
/** An edit is stored after this long a pause... */
const QUIET_MS = 1200;
/** ...and never later than this, however busy it stays (an X1's scan sends shots faster than any pause). */
const LATEST_MS = 5000;
/** When the oldest edit still waiting must be stored (0: none waits). */
let dueBy = 0;

/** After an edit, stores the open cave once things have been quiet for a moment, or have been busy for a while (call when `cave.version` changes). */
export function autosaveSoon() {
  if (!cave.hasCave || !(shelf.currentId || shelf.sample) || !unsaved() || shelf.full) return;
  clearTimeout(timer);
  const now = Date.now();
  dueBy ||= now + LATEST_MS;
  timer = setTimeout(() => {
    dueBy = 0;
    void storeOpenCave();
  }, Math.max(0, Math.min(QUIET_MS, dueBy - now)));
}

/** Stores the open cave now (before the page closes or another cave opens). */
export async function flush() {
  clearTimeout(timer);
  dueBy = 0;
  if (cave.hasCave && (shelf.currentId || shelf.sample) && unsaved()) await storeOpenCave();
  else await saving; // a save already on its way finishes first
}

/** `headOfOps` of a cave file image: which changes it holds, whatever their order ('' when unreadable). */
export async function headOfImage(image: string): Promise<string> {
  const ops = engine.imageOps(image);
  return ops === null ? '' : headOfOps(ops);
}

/** Writes a record's metadata only (no file) and puts it in `shelf.records`. False when the browser would not keep it. */
async function putMeta(next: ShelfRecord): Promise<boolean> {
  try {
    await put(next, null);
  } catch {
    return false;
  }
  shelf.records = sorted([...shelf.records.filter((r) => r.id !== next.id), next]);
  if (held?.id === next.id) held = next;
  return true;
}

/** Moves a cave to the shelf's Trash: kept as it is, no longer listed (nor matched by a sync file). False when it could not. */
export async function trashCave(id: string): Promise<boolean> {
  const rec = shelf.records.find((r) => r.id === id);
  if (!rec) return false;
  if (rec.trashedAt) return true;
  return putMeta({ ...rec, trashedAt: Date.now() });
}

/** Brings a cave back from the shelf's Trash. False when it is not kept here any more. */
export async function untrashCave(id: string): Promise<boolean> {
  const rec = shelf.records.find((r) => r.id === id);
  if (!rec) return false;
  const next = { ...rec };
  delete next.trashedAt;
  return putMeta(next);
}

/** Sets (or, with null, clears) the name this device shows a same-name copy under (`ShelfRecord.copyOf`). */
export async function setCopyOf(id: string, copyOf: CopyOf | null): Promise<boolean> {
  const rec = shelf.records.find((r) => r.id === id);
  if (!rec) return false;
  const next = { ...rec };
  if (copyOf) next.copyOf = copyOf;
  else delete next.copyOf;
  return putMeta(next);
}

/** Sets (or, with null, clears) Undo bring-in on a cave's record. */
export async function setBringInUndo(id: string, undo: BringInUndo | null): Promise<boolean> {
  const rec = shelf.records.find((r) => r.id === id);
  if (!rec) return false;
  const next = { ...rec };
  if (undo) next.bringInUndo = undo;
  else delete next.bringInUndo;
  return putMeta(next);
}

/**
 * Keeps the cave's newest save as the copy from before a bring-in, beside its timed earlier copies (none of them moves:
 * a good copy is never pushed out). It replaces the one from an earlier bring-in. False when there is no sound save to keep.
 */
export async function keepBeforeBringIn(id: string): Promise<boolean> {
  const bytes = await keptBytes(id);
  if (!bytes) return false;
  const bundle = await unpack(bytes).catch(() => null);
  if (!bundle || 'error' in bundle) return false; // a save that does not open is no copy to go back to
  try {
    const d = await db();
    const tx = writing(d, ['dxf']);
    tx.objectStore('dxf').put(bytes, beforeBringInKey(id));
    await done(tx);
    return true;
  } catch {
    return false;
  }
}

/** The copy kept before the last bring-in into this cave, or null. */
export async function beforeBringInBytes(id: string): Promise<Uint8Array | null> {
  if (!shelf.records.some((r) => r.id === id)) return null;
  try {
    const d = await db();
    const got = await new Promise<unknown>((resolve) => {
      const r = d.transaction('dxf').objectStore('dxf').get(beforeBringInKey(id));
      r.onsuccess = () => resolve(r.result ?? null);
      r.onerror = () => resolve(null);
    });
    return got instanceof Uint8Array ? got : null;
  } catch {
    return null;
  }
}

/**
 * Undo bring-in, on the shelf: the copy from before the bring-in becomes the cave's newest save again (the save it
 * replaces moves down as an earlier copy, as any sound save does) and is let go of, and the record forgets the bring-in.
 * The cave must not be open while this runs (the caller opens it again after). False when nothing could be put back.
 */
export async function putBackBeforeBringIn(id: string): Promise<boolean> {
  const rec = shelf.records.find((r) => r.id === id);
  const bytes = await beforeBringInBytes(id);
  if (!rec || !bytes) return false;
  const next: ShelfRecord = { ...rec, updated: Date.now() };
  delete next.bringInUndo;
  delete next.checked; // a new newest save: checked again
  try {
    await put(next, bytes, true);
    const d = await db();
    const tx = writing(d, ['dxf']);
    tx.objectStore('dxf').delete(beforeBringInKey(id));
    await done(tx);
  } catch {
    return false;
  }
  shelf.records = sorted(shelf.records.map((r) => (r.id === id ? next : r)));
  return true;
}

// Dev-only handle for tests and debugging in the browser console.
if (import.meta.env.DEV) (window as unknown as { __shelf: unknown }).__shelf = { shelf, loadShelf, storeOpenCave, changed };
