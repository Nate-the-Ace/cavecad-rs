import { inHere, Keeper } from './where.ts';
// Scan pages, station photos and LiDAR shots kept in this browser with a local cave (a cave that is not on the CaveCAD server: every cave of a free
// user, and a member's cave that has no room). The pages live in IndexedDB beside the cave on the shelf, keyed by
// the shelf record's id, travel inside the .cavecad file, and are written into the cave's `scans/` folder when it
// has one. This file is the part with no browser in it: keys, paths, the size rules and what happens when a path is
// added again, plus the store's contract and an in-memory store for tests. The IndexedDB store is
// `local-pages-idb.ts`; scans.svelte.ts uses both.

/** The largest page kept (the same limit the server has). */
export const MAX_PAGE_BYTES = 25 * 1024 * 1024;
/** The largest station clip kept (a video at `images/<id>.mp4` or `.mov`; crates/cave-photo `MAX_CLIP_BYTES`). */
export const MAX_CLIP_BYTES = 100 * 1024 * 1024;
/** How much one cave may keep in this browser: a soft cap, so one cave cannot fill the browser's storage. */
/** The largest clip depth file kept (`images/<id>.depth`, crates/cave-depth). */
export const MAX_DEPTH_BYTES = 40 * 1024 * 1024;
export const MAX_TOTAL_BYTES = 500 * 1024 * 1024;

/** One kept page, without its picture. */
export interface PageMeta {
  path: string;
  size: number;
  type: string;
  /** Milliseconds since 1970. */
  addedAt: number;
  /** SHA-256 of the bytes, hex, when known. */
  sha?: string;
}

/** One kept page with its picture. */
export interface StoredPage extends PageMeta {
  blob: Blob;
}

/** Where a local cave's pages are kept. */
export interface LocalPageStore {
  /** Keeps a page at `path` (replacing what was there). */
  put(cave: string, path: string, blob: Blob, meta?: { sha?: string; type?: string }): Promise<void>;
  get(cave: string, path: string): Promise<StoredPage | null>;
  /** The cave's pages, without their pictures. */
  list(cave: string): Promise<PageMeta[]>;
  remove(cave: string, path: string): Promise<void>;
  /** Forgets every page of the cave. */
  clearCave(cave: string): Promise<void>;
  /** Bytes kept for `cave`, or for every cave. */
  usage(cave?: string): Promise<number>;
}

const SEP = '\u0000';

/** The store key of a page. A cave id is needed: a sample, or a cave not stored on the shelf yet, has none. */
export function pageKey(cave: string, path: string): string {
  if (!cave || cave.includes(SEP)) throw new Error('A page needs the id of the cave it belongs to.');
  return `${cave}${SEP}${path}`;
}

/** The cave and path of a store key, or null when it is not one. */
export function splitKey(key: string): { cave: string; path: string } | null {
  const at = key.indexOf(SEP);
  if (at <= 0) return null;
  return { cave: key.slice(0, at), path: key.slice(at + 1) };
}

/** The lowest and highest key of a cave's pages (for an IndexedDB key range). */
export function caveRange(cave: string): [string, string] {
  return [`${cave}${SEP}`, `${cave}${SEP}￿`];
}

/** A page path as it is kept: forward slashes, no leading slash, no empty or `.` parts. Null for one that climbs out or is empty. */
export function cleanPath(path: string): string | null {
  const parts = path.replace(/\\/g, '/').split('/').filter((p) => p !== '' && p !== '.');
  if (!parts.length || parts.includes('..')) return null;
  return parts.join('/');
}

const PHOTO_KEY = /^images\/[0-7][0-9A-HJKMNP-TV-Z]{25}(-[0-9a-f]{8})?\.(jpg|jpeg|png|heic|heif|webp|mp4|mov)$/i;
const DEPTH_KEY = /^images\/[0-7][0-9A-HJKMNP-TV-Z]{25}(-[0-9a-f]{8})?\.depth$/;
const TRACK_KEY = /^images\/[0-7][0-9A-HJKMNP-TV-Z]{25}(-[0-9a-f]{8})?\.track\.json$/;
const LIDAR_KEY = /^lidar\/[A-Za-z0-9_:-][A-Za-z0-9_.:-]{0,99}\.cvcap$/;
/** A voice note (crates/cave-voice): `audio/` + its 26-character note id (+ `-<8 hex>` after a Re-record) + the recording's extension. */
const AUDIO_KEY = /^audio\/[0-7][0-9A-HJKMNP-TV-Z]{25}(-[0-9a-f]{8})?\.(m4a|aac|mp4|caf|wav|ogg|opus|webm|3gp|amr|mp3|flac)$/i;

/**
 * The reserved prefix of a scan page whose own path is shaped like a photo, track, LiDAR or voice note key. It starts
 * with `/`, which no page path kept before (or now) can: every one went through `cleanPath`, which drops a leading
 * slash. So a key kept earlier, such as `scans/x.png` (a page in a `scans` folder of its own), still reads back as itself.
 */
const SCAN_PREFIX = '/scans/';

/**
 * What a store key holds, by its shape: `images/<photo id>.<ext>` is a station photo (crates/cave-photo),
 * `images/<photo id>.track.json` a clip's direction track (lib/clip-track.ts), `images/<photo id>.depth` a clip's
 * depth (crates/cave-depth), `lidar/<shot id>.cvcap` an old CaveCAD Capture shot, carried, `audio/<note id>.<ext>` a voice note (crates/cave-voice), anything else a scan page (kept at its
 * path inside `scans/`).
 */
export function storeKind(key: string): 'photo' | 'lidar' | 'track' | 'depth' | 'audio' | 'scan' {
  if (PHOTO_KEY.test(key)) return 'photo';
  if (TRACK_KEY.test(key)) return 'track';
  if (DEPTH_KEY.test(key)) return 'depth';
  if (LIDAR_KEY.test(key)) return 'lidar';
  if (AUDIO_KEY.test(key)) return 'audio';
  return 'scan';
}

/** The store key of a scan page: its path, or `/scans/` + its path when that path would read as a photo, a track, a LiDAR shot or a voice note. */
export function scanStoreKey(path: string): string {
  return storeKind(path) !== 'scan' || path.startsWith(SCAN_PREFIX) ? `${SCAN_PREFIX}${path}` : path;
}

/** The scan page a store key holds (its path in `scans/`), or null for a photo, track, LiDAR or voice note key. */
export function scanPathOfKey(key: string): string | null {
  if (storeKind(key) !== 'scan') return null;
  return key.startsWith(SCAN_PREFIX) ? key.slice(SCAN_PREFIX.length) : key;
}

/** What adding a page at a path already kept does: `add` (new), `same` (already kept, nothing to do) or `replace`. */
export function mergeAction(kept: { size: number; sha?: string } | undefined, incoming: { size: number; sha?: string }): 'add' | 'same' | 'replace' {
  if (!kept) return 'add';
  if (kept.size === incoming.size && kept.sha && incoming.sha && kept.sha === incoming.sha) return 'same';
  return 'replace';
}

const MB = (n: number) => `${Math.round(n / (1024 * 1024))} MB`;
const some = (paths: string[]) => `${paths.slice(0, 3).join(', ')}${paths.length > 3 ? '…' : ''}`;

/** The largest file kept at a store key: a station clip (a photo key ending .mp4 or .mov) up to 100 MB, anything else 25 MB. */
export const limitOf = (key: string): number => (storeKind(key) === 'depth' ? MAX_DEPTH_BYTES : storeKind(key) === 'photo' && /\.(mp4|mov)$/i.test(key) ? MAX_CLIP_BYTES : MAX_PAGE_BYTES);

/**
 * Which pages go in when `incoming` is added to a cave that keeps `kept`: a page over 25 MB never does, and pages go
 * in, in order, until the cave's 500 MB is used (a page replacing one at the same path counts only what it adds).
 * `reason` says what was left out, in words, or is ''.
 */
export function planAdd(kept: { path: string; size: number }[], incoming: { path: string; size: number }[]): { accept: string[]; tooBig: string[]; noRoom: string[]; reason: string } {
  const sizes = new Map(kept.map((k) => [k.path, k.size]));
  let total = kept.reduce((n, k) => n + k.size, 0);
  const accept: string[] = [];
  const tooBig: string[] = [];
  const noRoom: string[] = [];
  for (const p of incoming) {
    if (p.size > limitOf(p.path)) {
      tooBig.push(p.path);
      continue;
    }
    const next = total - (sizes.get(p.path) ?? 0) + p.size;
    if (next > MAX_TOTAL_BYTES) {
      noRoom.push(p.path);
      continue;
    }
    total = next;
    sizes.set(p.path, p.size);
    accept.push(p.path);
  }
  const said: string[] = [];
  if (tooBig.length) said.push(`${tooBig.length} file${tooBig.length === 1 ? ' is' : 's are'} over ${MB(MAX_PAGE_BYTES)} (${MB(MAX_CLIP_BYTES)} for a clip) and ${tooBig.length === 1 ? 'was' : 'were'} not added (${some(tooBig)}).`);
  if (noRoom.length) said.push(`This cave already keeps ${MB(MAX_TOTAL_BYTES)} of scans, photos and voice notes ${inHere()}, so ${noRoom.length} file${noRoom.length === 1 ? ' was' : 's were'} not added (${some(noRoom)}). Hidden pages still count, because hiding deletes nothing.`);
  return { accept, tooBig, noRoom, reason: said.join(' ') };
}

/** What a cave keeps in this browser, by kind (bytes), and the room left of its 500 MB. */
export interface CaveSpace {
  photos: number;
  clips: number;
  notes: number;
  other: number;
  total: number;
  free: number;
}

/** The cave's space: station photos; clips with their direction tracks; voice notes (`audio/`); everything else (scan pages, LiDAR). */
export function caveSpace(kept: { path: string; size: number }[]): CaveSpace {
  const s: CaveSpace = { photos: 0, clips: 0, notes: 0, other: 0, total: 0, free: 0 };
  for (const k of kept) {
    const kind = storeKind(k.path);
    if (kind === 'track' || kind === 'depth' || (kind === 'photo' && /\.(mp4|mov)$/i.test(k.path))) s.clips += k.size;
    else if (kind === 'photo') s.photos += k.size;
    else if (kind === 'audio') s.notes += k.size;
    else s.other += k.size;
    s.total += k.size;
  }
  s.free = Math.max(0, MAX_TOTAL_BYTES - s.total);
  return s;
}

/** The space in words: `Photos 92 MB · Clips 230 MB · Notes 18 MB · 160 MB free of 500 MB` (scans named when any). */
export function spaceText(s: CaveSpace): string {
  const parts = [`Photos ${MB(s.photos)}`, `Clips ${MB(s.clips)}`, `Notes ${MB(s.notes)}`];
  if (s.other) parts.push(`Scans ${MB(s.other)}`);
  parts.push(`${MB(s.free)} free of ${MB(MAX_TOTAL_BYTES)}`);
  return parts.join(' · ');
}

/** True when clips take more than half of what the cave keeps here. */
export const clipsCrowd = (s: CaveSpace): boolean => s.clips > 0 && s.clips > s.total / 2;

/** A storage error in plain words. */
export function storageMessage(e: unknown): string {
  const name = (e as { name?: string } | null)?.name ?? '';
  if (name === 'QuotaExceededError') return `${Keeper()} has no space left for more scans. Free some space, or save the cave as a file with its scans, then try again.`;
  return `${Keeper()} would not keep the scans (its storage is blocked or full), so they are shown for now but will need adding again after a refresh.`;
}

/** A page store held in memory (tests). */
export class MemoryPageStore implements LocalPageStore {
  private pages = new Map<string, StoredPage>();

  async put(cave: string, path: string, blob: Blob, meta: { sha?: string; type?: string } = {}): Promise<void> {
    this.pages.set(pageKey(cave, path), { path, size: blob.size, type: meta.type || blob.type, addedAt: Date.now(), ...(meta.sha ? { sha: meta.sha } : {}), blob });
  }

  async get(cave: string, path: string): Promise<StoredPage | null> {
    return this.pages.get(pageKey(cave, path)) ?? null;
  }

  private of(cave: string): [string, StoredPage][] {
    const [lo, hi] = caveRange(cave);
    return [...this.pages].filter(([k]) => k >= lo && k <= hi);
  }

  async list(cave: string): Promise<PageMeta[]> {
    return this.of(cave).map(([, { blob: _blob, ...meta }]) => meta);
  }

  async remove(cave: string, path: string): Promise<void> {
    this.pages.delete(pageKey(cave, path));
  }

  async clearCave(cave: string): Promise<void> {
    for (const [k] of this.of(cave)) this.pages.delete(k);
  }

  async usage(cave?: string): Promise<number> {
    const all = cave === undefined ? [...this.pages.values()] : this.of(cave).map(([, p]) => p);
    return all.reduce((n, p) => n + p.size, 0);
  }
}

// The scans folder the desktop app remembers for each cave (a real path on this computer, read fresh from disk when
// the cave opens). Kept in localStorage, one value per cave; the storage is passed in so this runs in node.

/** The part of `localStorage` used here. */
export interface KeyValueStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

/** The one global folder the app remembered before folders were kept per cave: only ever offered, never read by itself. */
export const LEGACY_ROOT_KEY = 'cavecad.scans.lastRoot';

/** The key of a cave: `local` (its shelf record id) or `room` (its id on the CaveCAD server). '' when there is no id yet. */
export function caveKeyOf(kind: 'local' | 'room', id: string): string {
  return id ? `${kind}:${id}` : '';
}

/** Where a cave's remembered folder is kept in storage. '' for a cave with no key. */
export function rootKey(caveKey: string): string {
  return caveKey ? `cavecad.scans.root:${caveKey}` : '';
}

/** The folder remembered for a cave, or ''. */
export function readRoot(storage: KeyValueStorage | null, caveKey: string): string {
  const k = rootKey(caveKey);
  if (!k || !storage) return '';
  try {
    return storage.getItem(k) ?? '';
  } catch {
    return '';
  }
}

/** Remembers the folder for a cave. False when nothing was kept (no key, no path, or storage refused). */
export function writeRoot(storage: KeyValueStorage | null, caveKey: string, path: string): boolean {
  const k = rootKey(caveKey);
  if (!k || !path || !storage) return false;
  try {
    storage.setItem(k, path);
    return true;
  } catch {
    return false;
  }
}

/** Forgets the folder remembered for a cave. */
export function forgetRoot(storage: KeyValueStorage | null, caveKey: string): void {
  const k = rootKey(caveKey);
  if (!k || !storage) return;
  try {
    storage.removeItem(k);
  } catch {
    /* nothing to forget */
  }
}

/** A folder path compared as the file system would: one kind of slash, no trailing one, any case (macOS and Windows). */
const folderOf = (path: string): string => path.replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase();

/**
 * Desktop app: the scans folder pages added to a local cave are written into, or '' (kept in this browser only).
 * The cave's own project folder's `scans/` first, else the scans folder remembered for the cave. Never the folder the
 * pages were read from, nor one that holds it (`source`): they would be copied into themselves.
 */
export function scanWriteRoot(homeScans: string, remembered: string, source = ''): string {
  const root = homeScans || remembered;
  if (!root) return '';
  if (source) {
    const r = folderOf(root);
    const s = folderOf(source);
    if (s === r || s.startsWith(`${r}/`)) return '';
  }
  return root;
}

/** `path` from the folder `root` ('' for the folder itself), or null when it is not in it. */
function insideOf(root: string, path: string): string | null {
  const r = folderOf(root);
  const p = folderOf(path);
  if (!r || (p !== r && !p.startsWith(`${r}/`))) return null;
  return path.replace(/\\/g, '/').replace(/\/+$/, '').slice(r.length + 1);
}

/**
 * The folder path pages added from `source` are filed under: the picked folder's own name, but for the cave's own
 * `scans/` (`homeScans`) or a folder in it the path they already have there, so the same page is never listed twice.
 * A cave that already keeps pages (`kept`) under the folder's name goes on doing so: adding it again must not file them twice.
 */
export function addPrefix(homeScans: string, source: string, name: string, kept: Iterable<string> = []): string {
  for (const p of kept) if (p.startsWith(`${name}/`)) return name;
  return (homeScans && source ? insideOf(homeScans, source) : null) ?? name;
}

/**
 * Desktop app: where a page or folder of the Scans list may be on this computer, best first: the folder that was read,
 * the cave's own `scans/` (also for a page filed under that folder's own name), then the folder it was added from
 * (`added`: the name its pages were filed under, and its real path).
 */
export function revealPlaces(rel: string, at: { root: string; home: string; added: Iterable<[string, string]> }): { root: string; rel: string }[] {
  const out: { root: string; rel: string }[] = [];
  const add = (root: string, r: string) => {
    if (root && !out.some((o) => o.root === root && o.rel === r)) out.push({ root, rel: r });
  };
  for (const root of [at.root, at.home]) {
    add(root, rel);
    const name = root.split(/[\\/]/).pop() ?? '';
    const under = name ? insideOf(name, rel) : null;
    if (under !== null) add(root, under);
  }
  for (const [name, source] of at.added) {
    const under = name ? insideOf(name, rel) : rel;
    if (under !== null) add(source, under);
  }
  return out;
}

/** A page's place inside the cave's own `scans/` folder, whether or not the cave files it under that folder's name. */
export function homeRel(path: string): string {
  return path.startsWith('scans/') ? path.slice(6) : path;
}
/**
 * What the pages read from the cave's own `scans/` folder are called in the cave. A cave may keep its pages under the folder's
 * name (`scans/2024/p.jpg`) while the folder itself says `2024/p.jpg`: one file, which must be one page. `kept`: the paths the
 * cave keeps. Gives back only the names that change.
 */
export function homeNames(onDisk: Iterable<string>, kept: Iterable<string>): Map<string, string> {
  const have = new Set(kept);
  const under = [...have].some((p) => p.startsWith('scans/')) && ![...have].some((p) => !p.startsWith('scans/'));
  const out = new Map<string, string>();
  for (const p of onDisk) if (!p.startsWith('scans/') && !have.has(p) && (under || have.has(`scans/${p}`))) out.set(p, `scans/${p}`);
  return out;
}
/** Whether a page not being deleted is the same real file as `path`, so the file must stay. */
export function fileStillUsed(path: string, listed: Iterable<string>, deleting: ReadonlySet<string>): boolean {
  for (const p of listed) if (p !== path && !deleting.has(p) && homeRel(p) === homeRel(path)) return true;
  return false;
}

/**
 * After the cave's scans folder was read: every page ever seen in it (`seen`, null when it was never noted) and those
 * whose file is gone. The first time, a hidden page with no file counts as gone; later only a file that was there. A
 * page that never was in the folder (kept by the app alone) is never gone.
 */
export function folderRead(seen: readonly string[] | null, onDisk: Iterable<string>, hidden: Iterable<string>): { seen: string[]; gone: Set<string> } {
  const now = new Set(onDisk);
  const all = new Set([...(seen ?? hidden), ...now]);
  return { seen: [...all].sort(), gone: new Set([...all].filter((p) => !now.has(p))) };
}

/** What the Hidden list shows: hidden pages the app still has, without those whose file is gone. The marks stay in the cave. */
export function listedHidden(hidden: Iterable<string>, have: Iterable<string>, gone: ReadonlySet<string>): string[] {
  const held = new Set(have);
  return [...hidden].filter((p) => held.has(p) && !gone.has(p)).sort();
}
