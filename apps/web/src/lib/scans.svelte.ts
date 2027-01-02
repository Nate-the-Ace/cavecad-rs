// The open cave's scanned pages. Pages added in the Scans panel (picked, or dropped as files or a folder) are kept
// with the cave: a cave on the CaveCAD server uploads them (`cave-pages.svelte.ts`), so every device and everyone
// the cave is shared with sees them, and a page from the server is fetched the first time something shows it; a
// local cave (every cave of a free user) keeps them in this browser beside the cave on the shelf (`local-pages.ts`,
// `local-pages-idb.ts`), they travel inside its .cavecad file, and a cave with a project folder also gets them
// written into its `scans/`. Pages read from a folder on this machine some other way (a cave's own `scans/` folder,
// the copy kept from before pages were kept per cave) show too, with a way to keep them with the cave. A trip links
// a page by its path. Opening, starting or closing a cave lets go of every page of the last one (`clearScans`).
import { keeper } from './where';
import { readWaiting, scannedNames, waitingFor, writeWaiting } from './scanned-pages';
import { untrack } from 'svelte';
import { baseName, dropPageNative, isDesktop, listScansNative, pageScannerAvailable, pickFolderNative, readPageNative, readScanNative, revealNative, scanPagesNative, trashScanNative, typeOf, writeScanNative } from './desktop';
import { folderOff, isDerived, isHiddenPage, pageKey, type HeldPage, photoNames, scanKind, shownPages, type ScanKind } from './scan-tree';
import { isMobile, openPicker } from './deliver-file';
import { cleanPixels, inkOf } from './scan-clean';
import { CleanCache } from './clean-cache';
import { insidePolygon, scanOutline } from './scan-draw';
import { parseScanRef, placedRef } from './scan-ref';
import { engine, type ScanPlacement } from './engine';
import { MAX_PAGE_BYTES, cannotAdd, onServer, waitUntilAddable, deleteServerPages, fetchPage, pages, refreshPages, uploadPages } from './cave-pages.svelte';
import { cave, changed, clearPick, setPicks } from './cave.svelte';
import { room } from './room.svelte';
import { readOnly } from './readonly';
import { shelf } from './shelf.svelte';
import { currentHome, homeScansPath, writeScans } from './cavefolder.svelte';
import { LEGACY_ROOT_KEY, addPrefix, caveKeyOf, cleanPath, fileStillUsed, folderRead, homeNames, homeRel, listedHidden, mergeAction, planAdd, readRoot, revealPlaces, scanPathOfKey, scanStoreKey, scanWriteRoot, storageMessage, writeRoot, type KeyValueStorage } from './local-pages';
import { allPages, idbPages, scansDb } from './local-pages-idb';

interface DirHandle {
  name: string;
  values(): AsyncIterable<{ kind: 'file' | 'directory'; name: string; getFile?: () => Promise<File> } & Record<string, unknown>>;
  queryPermission?(o: { mode: 'read' }): Promise<string>;
  requestPermission?(o: { mode: 'read' }): Promise<string>;
}
type Picker = { showDirectoryPicker?: (o?: unknown) => Promise<DirHandle> };

/** What the Scans panel shows. Paths are relative to the scans folder. */
export const scans = $state({
  /** Name of the folder (or "dropped files"), for the toolbar. */
  folder: '',
  /** Every scan found, as paths (hidden ones too: hiding never lets go of a page). */
  paths: [] as string[],
  /** The scans the app lists and draws: `paths` without the ones hidden in CaveCAD. */
  shown: [] as string[],
  /** Pages hidden in CaveCAD (kept in the cave), for the Scans panel's Hidden list. */
  hidden: [] as string[],
  /** Folders taken out of Scans (kept in the cave), for the Scan folders window. */
  off: [] as string[],
  /** The scan on show, or empty. */
  selected: '',
  /** Object URL of the scan on show. */
  url: '',
  kind: 'image' as ScanKind,
  /** A folder remembered from last time that needs a click to be read again. */
  remembered: '',
  /** Folders (paths) the tree has folded. */
  collapsed: [] as string[],
  message: '',
  /** The pages on show came back from the copy this browser keeps (not read from the folder just now). */
  restored: false,
  /** Bytes of the kept copy, or 0. */
  keptBytes: 0,
  /** The real path of the folder the pages were read from (desktop app only), or ''. */
  root: '',
  /** Pages read so far while a folder is being read from disk, as `n of m`, or ''. */
  loading: '',
  /** Bumped when a page arrives from the server, so the views draw it. */
  fetched: 0,
});

/** A page read from the cave's own folder takes the name the cave keeps it by, so one file is never listed as two pages. */
function nameHomePages() {
  if (!fromHome.size) return;
  const kept = [...pages.list.map((pg) => pg.path), ...fromLocal, ...pendingLocal.keys()];
  for (const [from, to] of homeNames(fromHome, kept)) {
    const f = files.get(from);
    files.delete(from);
    fromHome.delete(from);
    fromHome.add(to);
    if (f && !files.has(to)) files.set(to, f);
    if (scans.selected === from) scans.selected = to;
  }
}

/** Lists the cave's own pages and this machine's together (each path once); what is shown leaves out hidden pages. */
function syncPaths() {
  nameHomePages();
  const all = new Set([...files.keys()].filter((p) => !isDerived(p)));
  for (const pg of pages.list) all.add(pg.path);
  const same = (a: string[], b: string[]) => a.length === b.length && a.every((x, i) => x === b[i]);
  const paths = [...all].sort();
  if (!same(paths, scans.paths)) scans.paths = paths; // left alone when nothing changed: every edit re-lists
  const hid = hiddenNow();
  const shown = shownPages(paths, hid);
  if (!same(shown, scans.shown)) scans.shown = shown;
  // a hidden page the app has nowhere, or whose file was deleted from the cave's folder, is not listed (its mark stays)
  const kept = new Set(pages.list.map((pg) => pageKey(pg.path)));
  const off = [...hid].filter((p) => p.endsWith('/')).map((p) => p.slice(0, -1));
  if (!same(off, scans.off)) scans.off = off;
  const alone = [...hid].filter((p) => !p.endsWith('/') && !folderOff(p, hid)); // a page in a removed folder is that folder's
  const list = listedHidden(alone, paths.map(pageKey), new Set([...goneFiles].filter((p) => !kept.has(p))));
  if (!same(list, scans.hidden)) scans.hidden = list;
  if (scans.selected && isHiddenPage(scans.selected, hid)) forgetSelection();
  // a hidden page picked in a view is let go of too
  if (hid.size && cave.picks.some((p) => p.kind === 'scan' && isHiddenPage(parseScanRef(p.id)?.path ?? '', hid))) clearPick();
}

// ---- Pages hidden in CaveCAD ----
// Hiding a page is the only way the app takes one away, and it deletes nothing: the page stays wherever it is kept
// (this browser, the server, a folder on disk, the cave's file) with its trip links, matches, outline and look. The
// cave keeps which pages are hidden (`engine.scanHidden`), so it travels and syncs like any other edit. Everything
// that lists or draws scans asks here: `scans.shown` for lists, `have` (false for a hidden page) for drawings.

const NONE: ReadonlySet<string> = new Set();
let hiddenSet: ReadonlySet<string> = NONE;
let hiddenFor = '';
/** The pages the open cave hides, read again whenever the cave changes. */
function hiddenNow(): ReadonlySet<string> {
  if (!cave.hasCave) return NONE;
  let key = '';
  try {
    key = `${cave.opened}:${engine.revision()}`;
  } catch {
    return hiddenSet; // the engine is not ready yet
  }
  if (key !== hiddenFor) {
    hiddenFor = key;
    try {
      // a folder taken out of Scans hides every page under it: kept in the same set, as `<folder>/`
      const list = [...engine.scanHidden(), ...engine.scanFoldersOff().map((f) => `${f}/`)];
      hiddenSet = list.length ? new Set(list) : NONE;
    } catch {
      hiddenSet = NONE;
    }
  }
  return hiddenSet;
}

/** True when the page (or a sketch on it) is hidden in CaveCAD. */
export const isHidden = (path: string): boolean => isHiddenPage(path, hiddenNow());

/** Hides a page in CaveCAD, or shows it again: one undoable edit in the Scans history. Nothing is deleted. */
export function setHidden(paths: string[], hide: boolean): string {
  if (!paths.length) return '';
  const r = engine.scanSetHidden(paths, hide);
  if (r.startsWith('error')) return r.replace(/^error: /, '');
  changed();
  syncPaths();
  return '';
}

/** Takes folders out of Scans or puts them back (one step in the Scans history). The problem, or ''. */
export function setFoldersOff(folders: string[], off: boolean): string {
  if (!folders.length) return '';
  const r = engine.scanSetFoldersOff(folders, off);
  if (r.startsWith('error')) return r.replace(/^error: /, '');
  changed();
  syncPaths();
  if (off && cave.picks.some((p) => p.kind === 'scanpage' && isHidden(p.id))) setPicks(cave.picks.filter((p) => p.kind !== 'scanpage' || !isHidden(p.id)));
  return '';
}

/** Every page of the cave with its size and where it is kept, for the Scan folders window. */
export function heldPages(): HeldPage[] {
  const kept = new Map(pages.list.map((pg) => [pg.path, pg.size] as const));
  return scans.paths.map((path) => ({ path, size: files.get(path)?.size ?? kept.get(path) ?? 0, here: files.has(path) && !fromServer.has(path), server: kept.has(path) }));
}

/** Hidden or not, pages whose file was in the cave's own scans folder and is not there any more (desktop app). */
let goneFiles: ReadonlySet<string> = NONE;
const seenKey = (root: string) => `cavecad.scans.seen:${root}`;
const readSeen = (root: string): string[] | null => {
  try {
    const v = JSON.parse(ls()?.getItem(seenKey(root)) ?? 'null');
    return Array.isArray(v) ? v.filter((p) => typeof p === 'string') : null;
  } catch {
    return null;
  }
};
const writeSeen = (root: string, seen: string[]) => {
  try {
    ls()?.setItem(seenKey(root), JSON.stringify(seen));
  } catch {
    /* not remembered: the next read starts over */
  }
};

/** The two names the cave may keep a file of its own `scans/` folder by. */
const bothNames = (p: string): string[] => [homeRel(p), `scans/${homeRel(p)}`];

/** Notes what the cave's scans folder holds now, so a page deleted from it leaves the Hidden list. */
function noteFolder(root: string, onDisk: string[]) {
  const r = folderRead(readSeen(root), onDisk.map(pageKey).flatMap(bothNames), [...hiddenNow()].filter((p) => !p.endsWith('/')));
  writeSeen(root, r.seen);
  goneFiles = r.gone;
  syncPaths();
}

/** Desktop app, when its window comes to the front: looks again at which files the cave's scans folder holds. */
export async function lookAtFolder(): Promise<void> {
  const home = currentHome();
  const root = isDesktop() && home ? homeScansPath(home) : '';
  if (!root) return;
  try {
    const list = await listScansNative(root);
    if (currentHome() === home) noteFolder(root, list.map((e) => e.path));
  } catch {
    /* the folder cannot be read (a drive not plugged in): nothing is taken for deleted */
  }
}

/** Pages just added are not gone, whatever was noted before; the next look at the folder notes the ones written there. */
function noteAdded(paths: Iterable<string>) {
  const fresh = new Set([...paths].map(pageKey).flatMap(bothNames));
  if (goneFiles.size) goneFiles = new Set([...goneFiles].filter((p) => !fresh.has(p)));
  const home = currentHome();
  const root = isDesktop() && home ? homeScansPath(home) : '';
  const seen = root ? readSeen(root) : null;
  if (seen) writeSeen(root, seen.filter((p) => !fresh.has(p)));
}

/** Pages added again at a path the cave hides come back into sight. */
function showAgain(paths: Iterable<string>) {
  const all = [...paths];
  // pages added by hand to a folder taken out of Scans bring the folder back: they were asked for
  const folders = [...new Set(all.map((p) => folderOff(pageKey(p), hiddenNow())).filter(Boolean))];
  if (folders.length) setFoldersOff(folders, false);
  const back = all.filter((p) => isHiddenPage(p, hiddenNow()));
  if (back.length) setHidden(back, false);
}

/** Reads the open cave's pages from the server again and lists them. */
export async function refreshCavePages(): Promise<void> {
  const before = pages.cave;
  await refreshPages();
  if (pages.cave !== before) {
    // another cave: the pages fetched for the last one are not this one's
    for (const p of fromServer) files.delete(p);
    fromServer.clear();
    images.clear();
  } else {
    // a page taken off the cave elsewhere goes from here too
    const kept = new Set(pages.list.map((pg) => pg.path));
    for (const p of [...fromServer]) if (!kept.has(p)) forgetPage(p);
  }
  syncPaths();
}

/**
 * Pages on show that are not kept with the cave yet (read from a folder on this machine, or the copy kept from
 * before). A local cave's own project folder pages count as kept: that folder is the cave's.
 */
export function notUploaded(): string[] {
  if (!cave.hasCave) return [];
  return shownPages(notKeptYet(), hiddenNow()); // a hidden page is out of sight: not counted, not offered
}

function notKeptYet(): string[] {
  if (onServer()) {
    if (!pages.cave) return []; // the server's list is not read yet
    const kept = new Set(pages.list.map((p) => p.path));
    return [...files.keys()].filter((p) => !isDerived(p) && !kept.has(p) && !fromServer.has(p));
  }
  if (cannotAdd()) return []; // a sample
  return [...files.keys()].filter((p) => !isDerived(p) && !fromLocal.has(p) && !pendingLocal.has(p) && !fromHome.has(p));
}

/** Keeps the pages on show that the cave does not keep yet with it (uploaded, or kept in this browser), at the paths trips link them by. */
export async function uploadLocal(): Promise<void> {
  const todo = new Map(notUploaded().map((p) => [p, files.get(p)!] as const));
  if (!todo.size) return;
  if (onServer()) {
    for (const p of await uploadPages(todo)) fromServer.add(p);
  } else {
    scans.message = await addLocal(todo, scans.root);
    if (scans.restored && !notUploaded().length) await forgetCopy(); // the copy from before is now the cave's
  }
  syncPaths();
}

// ---- Pages of a local cave, kept in this browser ----

/** Paths on show that are kept in this browser with the open (local) cave. */
const fromLocal = new Set<string>();
/**
 * Pages added to a local cave before it has a shelf id. A cave just started, opened from a file or imported is put on
 * the shelf a moment later (`storeOpenCave` is called right after it opens, and gives it its id when the write
 * finishes): its pages are shown at once and wait here, and `follow` keeps them under the id as soon as it exists.
 * A sample never gets an id until it is changed (then it is the person's own copy): `cannotAdd` refuses it before.
 */
const pendingLocal = new Map<string, File>();
/** Paths on show that were read from the open cave's own project folder (`scans/`). */
const fromHome = new Set<string>();
/** The shelf id whose pages are on show (`''` until `follow` has read them for the cave now open). */
let localKey = '';

const fileFrom = (path: string, blob: Blob, type = blob.type) => new File([blob], path.slice(path.lastIndexOf('/') + 1), { type: type || typeOf(path) });

async function shaOf(blob: Blob): Promise<string | undefined> {
  try {
    const d = await crypto.subtle.digest('SHA-256', await blob.arrayBuffer());
    return Array.from(new Uint8Array(d), (b) => b.toString(16).padStart(2, '0')).join('');
  } catch {
    return undefined;
  }
}

/** Keeps pages in this browser under the cave `key` (a page already kept, byte for byte, is left). A sentence when it could not, or ''. */
async function storeLocal(key: string, found: Map<string, File>): Promise<string> {
  try {
    const kept = new Map((await idbPages.list(key)).map((p) => [p.path, p] as const)); // store keys
    for (const [path, f] of found) {
      const sha = await shaOf(f);
      const at = scanStoreKey(path);
      if (mergeAction(kept.get(at), { size: f.size, sha }) === 'same') continue;
      await idbPages.put(key, at, f, { sha, type: f.type || typeOf(path) });
    }
    return '';
  } catch (e) {
    return storageMessage(e);
  }
}

/**
 * Desktop app: writes pages kept with a local cave into its scans folder (`scanWriteRoot`: the cave's own `scans/`,
 * else the folder remembered for it; never the folder `source` they were read from). Nothing is ever replaced: a
 * different file at a page's name sends the page to `name (2).ext` in the folder, while the app keeps showing it at
 * its own path. A sentence when a page could not be written (it is kept in this browser all the same), or ''.
 */
async function writeToFolder(found: Map<string, Blob>, source: string): Promise<string> {
  if (!isDesktop() || !found.size) return '';
  const home = currentHome();
  const key = rootCaveKey();
  const root = scanWriteRoot(home ? homeScansPath(home) : '', key ? readRoot(ls(), key) : '', source);
  if (!root) return '';
  let failed = 0;
  const wrote: string[] = [];
  const own = !!home && root === homeScansPath(home);
  for (const [page, blob] of found) {
    const path = own ? homeRel(page) : page; // never a scans/ inside the cave's own scans/
    try {
      if ((await writeScanNative(root, path, new Uint8Array(await blob.arrayBuffer()))) === path) wrote.push(path);
    } catch {
      failed += 1;
    }
  }
  // these files are in the folder now: one deleted from it later is known to be gone
  const seen = readSeen(root);
  if (seen) writeSeen(root, [...new Set([...seen, ...wrote.map(pageKey).flatMap(bothNames)])]);
  if (!failed) return '';
  return failed === 1 && found.size === 1 ? 'The page was kept, but could not be written to the scans folder.' : `The pages were kept, but ${failed === found.size ? 'they' : `${failed} of them`} could not be written to the scans folder.`;
}

/**
 * Adds pages to the open local cave: shown at once, kept in this browser (or held until the cave has its shelf id),
 * and written into the cave's own `scans/` folder when it has one (the desktop app: else the scans folder remembered
 * for the cave). `source`: the real path of the folder they were read from, when known. Gives back what to tell the
 * person, or ''.
 */
async function addLocal(found: Map<string, File>, source = ''): Promise<string> {
  const clean = new Map<string, File>();
  for (const [p, f] of found) {
    const c = cleanPath(p);
    if (c) clean.set(c, f);
  }
  const key = shelf.currentId;
  let kept: { path: string; size: number }[] = [...pendingLocal].map(([path, f]) => ({ path, size: f.size }));
  if (key) {
    try {
      kept = [...kept.filter((k) => !fromLocal.has(k.path)), ...(await idbPages.list(key)).map((p) => ({ path: scanPathOfKey(p.path) ?? p.path, size: p.size }))];
    } catch {
      /* counted as empty: the write below says what is wrong */
    }
  }
  const plan = planAdd(kept, [...clean].map(([path, f]) => ({ path, size: f.size })));
  const accepted = new Map(plan.accept.map((p) => [p, clean.get(p)!] as const));
  for (const [p, f] of accepted) {
    files.set(p, f);
    images.delete(p); // a page added again at the same path is drawn afresh
    const u = mapUrls.get(p);
    if (u) URL.revokeObjectURL(u);
    mapUrls.delete(p);
  }
  syncPaths();
  noteAdded(accepted.keys());
  const said = [plan.reason];
  if (key && key === localKey) {
    for (const p of accepted.keys()) fromLocal.add(p);
    said.push(await storeLocal(key, accepted));
  } else for (const [p, f] of accepted) pendingLocal.set(p, f);
  const home = currentHome();
  if (home && accepted.size) said.push(await writeScans(home, accepted));
  said.push(await writeToFolder(accepted, source));
  return said.filter(Boolean).join(' ');
}

/**
 * Pages that came inside a cave file just opened: shown, and kept with the cave when it is a local one (they are
 * held until the cave has its shelf id). A page already on show is left as it is.
 */
export function adoptBundled(list: { path: string; file: File }[]) {
  const fresh = list.filter((b) => scanKind(b.path) && !isDerived(b.path) && !files.has(b.path));
  for (const b of fresh) addRemoteFile(b.path, b.file);
  if (!fresh.length || !cave.hasCave || onServer()) return;
  const key = shelf.currentId;
  const todo = new Map(fresh.map((b) => [b.path, b.file] as const));
  if (key && key === localKey) {
    for (const p of todo.keys()) fromLocal.add(p);
    void storeLocal(key, todo).then((m) => m && (scans.message = m));
  } else for (const [p, f] of todo) pendingLocal.set(p, f);
}

/** The paths kept with the open local cave (on show), for saving into its file. */
export const localPaths = (): string[] => [...new Set([...fromLocal, ...pendingLocal.keys()])].filter((p) => files.has(p));

/**
 * Follows the open cave: once a local cave has its shelf id, its pages kept in this browser are shown, pages added
 * before it had one are kept under it, and the copy kept from before (one global copy, from before pages were kept per
 * cave) is offered. Call once, at start-up.
 */
export function startLocalScans(): () => void {
  return $effect.root(() => {
    $effect(() => {
      void cave.opened;
      void cave.hasCave;
      void shelf.currentId;
      void onServer(); // reads the account: a member signing in or out
      untrack(() => void follow());
    });
    // Hiding or showing a page (here, by undo, or on another device) changes what is listed.
    $effect(() => {
      void cave.version;
      void cave.opened;
      untrack(() => syncPaths());
    });
    $effect(() => {
      if (!isDesktop()) return;
      const look = () => void lookAtFolder();
      window.addEventListener('focus', look);
      return () => window.removeEventListener('focus', look);
    });
  });
}

/** The `cave.opened` the copy from before was last looked at for. */
let legacyFor = -1;
/** The shelf id of a cave on the server whose pages kept in this browser were shown (reset when another cave opens). */
let shownLocalFor = '';

async function follow(): Promise<void> {
  if (!cave.hasCave) return;
  const opened = cave.opened;
  if (onServer()) {
    await rootFollow(opened);
    if (cave.opened !== opened) return;
    if (legacyFor !== opened) {
      legacyFor = opened;
      await offerCopy(opened, ''); // shown with a way to upload it, as before
    }
    // Pages kept in this browser while the cave was a local one (before its owner signed in) are shown with a way
    // to upload them.
    const id = shelf.currentId;
    if (id && id !== shownLocalFor) {
      shownLocalFor = id;
      try {
        const stored = (await allPages(id)).flatMap((pg) => {
          const path = scanPathOfKey(pg.path);
          return path ? [{ ...pg, path }] : [];
        });
        if (cave.opened !== opened) return;
        for (const pg of stored) if (!files.has(pg.path)) files.set(pg.path, fileFrom(pg.path, pg.blob, pg.type));
        syncPaths();
      } catch {
        /* none */
      }
    }
    return;
  }
  const id = shelf.currentId;
  if (!id || id === localKey) return;
  const before = localKey;
  localKey = id;
  const stale = () => localKey !== id || cave.opened !== opened;
  // The same cave with a new id (it was taken off the shelf, then kept again): its pages go with it.
  if (before) for (const p of fromLocal) if (files.has(p) && !pendingLocal.has(p)) pendingLocal.set(p, files.get(p)!);
  let stored: Awaited<ReturnType<typeof allPages>> = [];
  try {
    stored = (await allPages(id)).flatMap((pg) => {
      const path = scanPathOfKey(pg.path);
      return path ? [{ ...pg, path }] : [];
    });
  } catch {
    /* nothing kept, or storage blocked: pages added now say so */
  }
  if (stale()) return;
  for (const pg of stored) {
    if (!files.has(pg.path)) files.set(pg.path, fileFrom(pg.path, pg.blob, pg.type));
    fromLocal.add(pg.path);
  }
  const waiting = new Map(pendingLocal);
  pendingLocal.clear();
  for (const p of waiting.keys()) fromLocal.add(p);
  syncPaths();
  if (waiting.size) {
    const m = await storeLocal(id, waiting);
    if (m && !stale()) scans.message = m;
  }
  if (!stale()) await rootFollow(opened); // desktop: the cave's own folder is read again, fresh from disk
  if (!stored.length && !waiting.size && legacyFor !== opened && !stale()) {
    legacyFor = opened;
    await offerCopy(opened, id);
  }
}

/**
 * The copy of a folder's pages kept in this browser before pages were kept per cave. A local cave that keeps matches, outlines or
 * links for any of its pages takes it over (kept with the cave, and the old copy cleared); otherwise it is shown with a way to keep
 * it with the cave. `key` is the local cave's shelf id, or '' for a cave on the server.
 */
async function offerCopy(opened: number, key: string): Promise<void> {
  const copy = await readCopy();
  if (!copy || cave.opened !== opened || (key && localKey !== key)) return;
  const linked = new Set(engine.scanKeptPages());
  const linksIt = [...copy.found.keys()].some((p) => linked.has(p));
  if (!key && !linksIt) return; // a cave on the server: only offered to one whose trips use it
  const mine = key && linksIt;
  for (const [p, f] of copy.found) if (!files.has(p)) files.set(p, f);
  if (mine) {
    for (const p of copy.found.keys()) fromLocal.add(p);
    const m = await storeLocal(key, copy.found);
    if (!m) await forgetCopy();
    scans.message = m || `The scans ${keeper()} kept from ${copy.name} are now kept with this cave.`;
  } else {
    scans.restored = true;
    scans.keptBytes = copy.bytes;
    if (!scans.folder) scans.folder = copy.name;
  }
  syncPaths();
}

/** Desktop app: the folders pages were added from this visit, by the name their pages are filed under (for Reveal). */
const addedFrom = new Map<string, string>();

/** Pages fetched from the server for the open cave (dropped when another cave opens). */
const fromServer = new Set<string>();
const fetching = new Set<string>();
/** Starts fetching a page of the cave that this browser does not hold yet. */
function ensure(path: string) {
  if (files.has(path) || fetching.has(path)) return;
  const page = pages.list.find((p) => p.path === path);
  if (!page) return;
  fetching.add(path);
  const cave = pages.cave;
  void fetchPage(page).then((f) => {
    fetching.delete(path);
    if (!f || pages.cave !== cave) return; // another cave opened while it came
    files.set(path, f);
    fromServer.add(path);
    scans.fetched += 1;
    if (scans.selected === path && !scans.url) scans.url = URL.createObjectURL(f);
  });
}

/**
 * Adds pages to the cave (a folder keeps its name as the pages' first folder), shown here at once: uploaded to the
 * server for a cave on it, else kept in this browser with the cave. Refused, with the reason in the panel, when pages
 * cannot be added (a sample; on the server: not signed in, a watcher).
 */
async function addToCave(folder: string, found: Map<string, File>, source = '') {
  if (onServer() && cannotAdd()) scans.message = 'Getting the cave ready on the CaveCAD server…';
  const no = await waitUntilAddable();
  if (no) {
    scans.message = no;
    return;
  }
  const from = folder;
  if (source) {
    const home = currentHome();
    folder = addPrefix(home ? homeScansPath(home) : '', source, folder, [...pages.list.map((p) => p.path), ...fromLocal, ...pendingLocal.keys()]);
  }
  const picked = new Map<string, File>();
  for (const [p, f] of found) if (scanKind(p) && !isDerived(p)) picked.set(folder ? `${folder}/${p}` : p, f);
  if (!picked.size) {
    scans.message = 'No scans (pictures or PDFs) were found there.';
    return;
  }
  if (source && folder === from) addedFrom.set(folder, source);
  // a PDF goes in as one JPEG per page (pdf-pages.ts); the PDF itself is never kept
  let named = picked;
  if ([...picked.keys()].some((p) => scanKind(p) === 'pdf')) {
    const { splitPdfs } = await import('./pdf-pages');
    const { pages, failed, present } = await splitPdfs(picked, (text) => (scans.message = text));
    named = pages;
    scans.message = [
      failed.length ? `${failed.join(', ')} could not be read as a PDF, so ${failed.length === 1 ? 'it was' : 'they were'} left out.` : '',
      present ? `${present} PDF page${present === 1 ? ' was' : 's were'} already there as ${present === 1 ? 'a picture' : 'pictures'}, so ${present === 1 ? 'it was' : 'they were'} not made again.` : '',
    ].filter(Boolean).join(' ');
    if (!named.size) return;
  } else scans.message = '';
  showAgain(named.keys()); // a page added again at a hidden path is in sight again
  if (!onServer()) {
    const pdf = scans.message;
    const said = await addLocal(named, source);
    scans.message = [pdf, said].filter(Boolean).join(' ');
    return;
  }
  // shown here at once (a page that will not fit is never listed: the upload names it)
  for (const [p, f] of named) if (f.size <= MAX_PAGE_BYTES) files.set(p, f);
  syncPaths();
  for (const p of await uploadPages(named)) fromServer.add(p); // the cave's now: gone from here when another cave opens
  syncPaths();
}

/** Lets go of a page taken off the cave (this computer's copy too). */
export function forgetPage(path: string) {
  if (scanner.here) void letGoScanned(path);
  files.delete(path);
  fromServer.delete(path);
  fromLocal.delete(path);
  pendingLocal.delete(path);
  fromHome.delete(path);
  images.delete(path);
  cleanCache.forget(path);
  const u = mapUrls.get(path);
  if (u) URL.revokeObjectURL(u);
  mapUrls.delete(path);
  if (scans.selected === path) forgetSelection();
  syncPaths();
}

/**
 * Deletes pages from the cave for good: from the server (for everyone the cave is shared with), from this browser, and,
 * in the desktop app, the file in the cave's own `scans/` folder goes to the system Trash. A folder pages were added
 * from is never touched. A page whose matches or outline the cave keeps leaves them there: adding it again at the same
 * path brings them back. What could not be deleted stays listed and is said in the panel.
 */
export async function deletePages(paths: string[]): Promise<void> {
  if (!paths.length || !cave.hasCave) return;
  if (readOnly.on || room.role === 'watcher') {
    scans.message = 'You can look at this cave’s scans but not delete them.';
    return;
  }
  const opened = cave.opened;
  const key = shelf.currentId;
  const home = currentHome();
  const root = isDesktop() && home ? homeScansPath(home) : '';
  const said: string[] = [];
  let todo = paths;
  scans.message = `Deleting ${paths.length} page${paths.length === 1 ? '' : 's'}…`;
  if (onServer()) {
    if (!pages.cave) {
      scans.message = 'Can’t reach the CaveCAD server, so nothing was deleted. Try again once the cave shows Synced.';
      return;
    }
    const kept = new Set(pages.list.map((p) => p.path));
    const there = paths.filter((p) => kept.has(p));
    if (there.length) {
      const { gone, problem } = await deleteServerPages(there);
      const off = new Set(gone);
      todo = paths.filter((p) => !kept.has(p) || off.has(p)); // still on the server: left alone everywhere
      if (problem) said.push(problem);
    }
  }
  const going = new Set(todo);
  const done: string[] = [];
  let stuck = 0;
  for (const p of todo) {
    try {
      // the real file goes only when no page that stays is the same file
      if (root && !fileStillUsed(p, scans.paths, going) && !(await trashScanNative(root, p)) && homeRel(p) !== p) await trashScanNative(root, homeRel(p));
      if (key) await idbPages.remove(key, scanStoreKey(p));
      done.push(p);
    } catch {
      stuck += 1;
    }
  }
  if (cave.opened !== opened) return; // another cave is open now: its pages are not these
  if (stuck) said.push(`${stuck} page${stuck === 1 ? '' : 's'} could not be deleted from this computer.`);
  const off = new Set(done);
  for (const p of done) forgetPage(p);
  if (cave.picks.some((p) => p.kind === 'scanpage' && off.has(p.id))) setPicks(cave.picks.filter((p) => p.kind !== 'scanpage' || !off.has(p.id)));
  if (done.length) said.unshift(`${done.length} page${done.length === 1 ? '' : 's'} deleted.`);
  scans.message = said.join(' ');
}

/** While true, a folder read by the pickers is added to the cave instead of being shown from this machine. */
let adding = false;

const files = new Map<string, File>();
/** Object URLs of scans the map draws, kept so they are made once. */
const mapUrls = new Map<string, string>();
/** The scans database: the remembered folder, the copy kept from before, and local caves' pages (local-pages-idb.ts). */
const db = scansDb;

async function keep(handle: DirHandle | null) {
  try {
    const d = await db();
    await new Promise<void>((resolve, reject) => {
      const tx = d.transaction('folder', 'readwrite');
      if (handle) tx.objectStore('folder').put(handle, 'last');
      else tx.objectStore('folder').delete('last');
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
  } catch {
    /* not remembered: private window or no support */
  }
}

async function recall(): Promise<DirHandle | null> {
  try {
    const d = await db();
    return await new Promise((resolve) => {
      const r = d.transaction('folder').objectStore('folder').get('last');
      r.onsuccess = () => resolve((r.result as DirHandle | undefined) ?? null);
      r.onerror = () => resolve(null);
    });
  } catch {
    return null;
  }
}

/**
 * The copy of a folder's pages this browser kept before pages were kept with each cave (one copy for the whole
 * browser, no longer written), or null. A cave takes it over when it opens (`offerCopy`).
 */
async function readCopy(): Promise<{ name: string; bytes: number; found: Map<string, File> } | null> {
  try {
    const d = await db();
    const meta = await new Promise<{ name: string; bytes: number } | undefined>((resolve) => {
      const r = d.transaction('folder').objectStore('folder').get('copy');
      r.onsuccess = () => resolve(r.result);
      r.onerror = () => resolve(undefined);
    });
    if (!meta) return null;
    const found = new Map<string, File>();
    await new Promise<void>((resolve) => {
      const r = d.transaction('files').objectStore('files').openCursor();
      r.onsuccess = () => {
        const c = r.result;
        if (!c) return resolve();
        if (c.value instanceof Blob) found.set(String(c.key), c.value as File);
        c.continue();
      };
      r.onerror = () => resolve();
    });
    return found.size ? { name: meta.name, bytes: meta.bytes, found } : null;
  } catch {
    return null;
  }
}

/** Throws away the kept copy (the folder on disk is untouched). */
export async function forgetCopy() {
  try {
    const d = await db();
    await new Promise<void>((resolve) => {
      const tx = d.transaction(['files', 'folder'], 'readwrite');
      tx.objectStore('files').clear();
      tx.objectStore('folder').delete('copy');
      tx.oncomplete = () => resolve();
      tx.onerror = () => resolve();
    });
  } catch {
    /* nothing kept */
  }
  scans.keptBytes = 0;
  scans.restored = false;
}

let remembered: DirHandle | null = null;
/** Desktop app: the real path of the folder read last time, or ''. */
let rememberedRoot = '';

/** Looks for a folder remembered from last time (call once when the panel opens). */
let starting: Promise<void> | null = null;

export function checkRemembered(): Promise<void> {
  // Once only, however many parts of the app ask: the app at start-up and the panel. Nothing is read by itself: a
  // cave's pages come with the cave (`follow`), and the folder used last time is offered to read again with a click.
  starting ??= (async () => {
    if (isDesktop()) {
      offerLegacy();
      return;
    }
    remembered = await recall();
    scans.remembered = remembered?.name ?? '';
  })();
  return starting;
}

async function walk(dir: DirHandle, prefix: string, out: Map<string, File>, budget: { n: number }) {
  for await (const entry of dir.values()) {
    if (budget.n <= 0) return;
    if (entry.kind === 'directory') {
      if (entry.name.startsWith('.')) continue;
      await walk(entry as unknown as DirHandle, `${prefix}${entry.name}/`, out, budget);
    } else if (scanKind(`${prefix}${entry.name}`)) {
      budget.n -= 1;
      out.set(`${prefix}${entry.name}`, await entry.getFile!());
    }
  }
}

/**
 * Shows the pages read from a folder: the last folder's pages go, the cave's own pages (from the server or kept in
 * this browser) stay. `home`: the folder is the open cave's own `scans/`. `source`: its real path (desktop app).
 */
function load(name: string, found: Map<string, File>, home = false, source = '', add = adding) {
  if (add) {
    void addToCave(name, found, source);
    return;
  }
  forgetSelection();
  for (const u of mapUrls.values()) URL.revokeObjectURL(u);
  mapUrls.clear();
  images.clear();
  for (const p of [...files.keys()]) if (!fromServer.has(p) && !fromLocal.has(p) && !pendingLocal.has(p)) files.delete(p);
  fromHome.clear();
  for (const [p, f] of found) {
    files.set(p, f);
    if (home) fromHome.add(p);
  }
  scans.folder = name;
  // Trimmed pages stay loaded (the views draw them) but are not the person's own scans: not listed here.
  syncPaths();
  scans.collapsed = [];
  scans.restored = false;
  scans.message = '';
}

/** `localStorage`, or null where it is not there. */
function ls(): KeyValueStorage | null {
  try {
    return typeof localStorage === 'undefined' ? null : localStorage;
  } catch {
    return null;
  }
}

/**
 * Desktop app: the key the open cave's scans folder is remembered under: `local:<shelf id>` for a local cave,
 * `room:<room id>` for a cave on the server. '' for a sample, no cave, or a cave with no id yet (see `pendingRoot`).
 */
function rootCaveKey(): string {
  if (!cave.hasCave || shelf.sample) return '';
  if (onServer()) return caveKeyOf('room', engine.roomId());
  return caveKeyOf('local', shelf.currentId);
}

/** A folder opened for a cave that has no key yet: remembered under it as soon as it has one. */
let pendingRoot = '';
/** The cave (`opened:key`) whose remembered folder was last read by `rootFollow`. */
let rootFor = '';

/**
 * Desktop app: offers the old global folder (remembered before folders were kept per cave) with the Reopen button,
 * unless the open cave has its own. It is never read by itself.
 */
function offerLegacy() {
  rememberedRoot = '';
  scans.remembered = '';
  const key = rootCaveKey();
  if (key && readRoot(ls(), key)) return;
  let old = '';
  try {
    old = ls()?.getItem(LEGACY_ROOT_KEY) ?? '';
  } catch {
    /* nothing remembered */
  }
  rememberedRoot = old;
  scans.remembered = old ? baseName(old) : '';
}

/**
 * Desktop app, when a cave opens (called by `follow`): a folder opened before the cave had an id is remembered now;
 * the cave's own folder is read fresh from disk (alongside the cave's own pages); a cave with none is offered the old
 * global one.
 */
async function rootFollow(opened: number): Promise<void> {
  if (!isDesktop()) return;
  const key = rootCaveKey();
  if (!key) {
    offerLegacy();
    return;
  }
  if (pendingRoot) {
    writeRoot(ls(), key, pendingRoot);
    pendingRoot = '';
    rootFor = `${opened}:${key}`;
    scans.remembered = '';
    return;
  }
  const tag = `${opened}:${key}`;
  if (rootFor === tag) return;
  rootFor = tag;
  if (currentHome()) {
    // the cave's own folder is the one read (`openScans`); a folder remembered from before would replace it
    scans.remembered = '';
    rememberedRoot = '';
    return;
  }
  const root = readRoot(ls(), key);
  if (!root) {
    offerLegacy();
    return;
  }
  scans.remembered = '';
  rememberedRoot = '';
  // A folder that cannot be read says so once (in `openNative`) and is kept remembered: it may be a drive not plugged in.
  await openNative(root, false, () => cave.opened === opened && rootCaveKey() === key);
}

/**
 * Desktop app: reads a folder straight from disk by its real path. The path is remembered for the open
 * cave (so the folder comes back fresh whenever the cave opens, with nothing to pick, and a changed page is the
 * changed page), and is what Reveal opens. No copy is kept in the browser. `still`: false once the cave it was
 * read for is gone (the pages are then dropped). `add`: its pages are added to the cave (Add scans), and the folder is
 * neither shown nor remembered: the pages are the cave's now, at their own paths.
 */
export async function openNative(root: string, home = false, still: () => boolean = () => true, add = false): Promise<boolean> {
  scans.loading = 'Reading the folder…';
  try {
    const list = (await listScansNative(root)).filter((e) => scanKind(e.path));
    const found = new Map<string, File>();
    let next = 0;
    let done = 0;
    const worker = async () => {
      while (next < list.length) {
        const e = list[next++];
        const bytes = await readScanNative(root, e.path);
        found.set(e.path, new File([bytes], e.path.slice(e.path.lastIndexOf('/') + 1), { type: typeOf(e.path) }));
        done += 1;
        if (done % 10 === 0) scans.loading = `Reading the scans: ${done} of ${list.length}`;
      }
    };
    await Promise.all(Array.from({ length: Math.min(6, list.length) }, worker));
    if (!still()) return false; // another cave opened while it was read: its pages must not land in that one
    load(baseName(root), found, home, root, add);
    if (add) return true;
    scans.root = root;
    scans.keptBytes = 0;
    setRealRoot(scans.folder, root);
    if (home) noteFolder(root, list.map((e) => e.path));
    if (!home && cave.hasCave && !shelf.sample) {
      // remembered for this cave (the cave's own `scans/` folder is not: it comes with the cave's folder)
      const key = rootCaveKey();
      if (key) writeRoot(ls(), key, root);
      else pendingRoot = root;
    }
    return true;
  } catch (e) {
    if (!still()) return false;
    scans.message = `The folder could not be read: ${e instanceof Error ? e.message : String(e)}`;
    return false;
  } finally {
    scans.loading = '';
  }
}

/** Desktop app: where a page or folder may really be, best first (none: no folder is known). */
export function realPlaces(rel: string): { root: string; rel: string }[] {
  const home = currentHome();
  return revealPlaces(rel, { root: scans.root, home: home ? homeScansPath(home) : '', added: addedFrom });
}

/** Desktop app: opens Finder or Explorer on a page or folder, at the first place it really is. */
export async function revealReal(rel: string): Promise<boolean> {
  let why = '';
  for (const at of realPlaces(rel)) {
    try {
      await revealNative(at.root, at.rel);
      scans.message = '';
      return true;
    } catch (e) {
      const m = e instanceof Error ? e.message : String(e);
      if (!m.includes('not there any more')) why = m;
    }
  }
  scans.message = why ? `Could not show it: ${why}` : `${rel.slice(rel.lastIndexOf('/') + 1)} is not in the scans folder on this computer: CaveCAD has its own copy.`;
  return false;
}

/** Add scans: picks a folder and uploads its pages to the cave (they keep the folder's name). False if cancelled. */
export async function addScans(): Promise<boolean> {
  const no = cannotAdd();
  // Still being put on the server is not a reason to refuse the pick: the upload waits for it.
  if (no && !no.startsWith('This cave is still being put')) {
    scans.message = no;
    return false;
  }
  adding = true;
  try {
    return await pickFolder();
  } finally {
    adding = false;
  }
}

/** Whether this device has a page scanner (the iPhone and iPad apps). */
export const scanner = $state({ here: false });
void pageScannerAvailable().then((v) => (scanner.here = v));

/** Scans paper pages with the device's camera into the open cave, and shows the first. False when nothing was scanned. */
export async function scanPaper(): Promise<boolean> {
  const no = cannotAdd();
  if (no && !no.startsWith('This cave is still being put')) {
    scans.message = no;
    return false;
  }
  const opened = cave.opened;
  let got: Awaited<ReturnType<typeof scanPagesNative>>;
  try {
    got = await scanPagesNative();
  } catch (e) {
    scans.message = `The page scanner stopped: ${e instanceof Error ? e.message : String(e)}`;
    return false;
  }
  if (!got.pages.length) return false;
  // a cave just started gets its shelf id a moment after it opens: without one its pages could not be found again
  for (let i = 0; i < 50 && !shelf.currentId && !engine.roomId() && cave.opened === opened; i++) await new Promise((r) => setTimeout(r, 200));
  const names = scannedNames(new Date(), got.pages.length);
  const ids = { room: engine.roomId() ?? '', shelf: shelf.currentId ?? '' };
  writeWaiting(ls(), [...readWaiting(ls()), ...got.pages.map((file, i) => ({ file, path: names[i], ...ids }))]);
  await keepScanned();
  if (files.has(names[0])) select(names[0]);
  if (got.missed) scans.message = `${got.missed} page${got.missed === 1 ? '' : 's'} could not be saved on this device. Scan ${got.missed === 1 ? 'it' : 'them'} again.`;
  return true;
}

let keepingScanned = false;
/**
 * Shows the open cave's scanned pages that it does not have yet, and keeps them with it. A page's file on this device is
 * deleted only once the cave has the page, so what cannot go up now (no signal) is tried again the next time.
 */
export async function keepScanned(): Promise<void> {
  if (keepingScanned || !scanner.here || !cave.hasCave) return;
  const opened = cave.opened;
  const mine = waitingFor(readWaiting(ls()), engine.roomId() ?? '', shelf.currentId ?? '');
  if (!mine.length) return;
  keepingScanned = true;
  try {
    const found = new Map<string, File>();
    for (const w of mine) {
      const f = files.get(w.path) ?? (await readPageNative(w.file).then((b) => new File([b], w.path, { type: 'image/jpeg' })).catch(() => null));
      if (cave.opened !== opened) return;
      if (!f) continue;
      files.set(w.path, f);
      found.set(w.path, f);
    }
    syncPaths();
    if (!found.size || (onServer() && (room.status === 'offline' || !navigator.onLine))) return;
    await addToCave('', found);
    if (cave.opened !== opened) return;
    const key = shelf.currentId;
    const has = onServer() ? new Set(pages.list.map((p) => p.path)) : new Set(key ? (await idbPages.list(key)).map((p) => scanPathOfKey(p.path) ?? p.path) : []);
    for (const w of mine) if (has.has(w.path)) await letGoScanned(w.path);
    // the ones that did not go up are still here and go by themselves later: nothing to add again
    if (mine.some((w) => !has.has(w.path))) pages.problem = '';
  } catch {
    // tried again the next time
  } finally {
    keepingScanned = false;
  }
}

/** Forgets a scanned page of the open cave that waited, and deletes its file: the cave has it, or it was deleted. */
async function letGoScanned(path: string): Promise<void> {
  const all = readWaiting(ls());
  const w = waitingFor(all, engine.roomId() ?? '', shelf.currentId ?? '').find((x) => x.path === path);
  if (!w) return;
  writeWaiting(ls(), all.filter((x) => x.file !== w.file));
  await dropPageNative(w.file).catch(() => undefined);
}

/** Picks a scans folder and reads its picture and PDF files. Returns false if the person cancelled. */
export async function pickFolder(): Promise<boolean> {
  // a tablet has no folder dialog, not in the app either: its own sheet offers photos, the camera and Files
  if (isMobile()) return pickPages();
  if (isDesktop()) {
    const root = await pickFolderNative();
    return root ? openNative(root, false, undefined, adding) : false;
  }
  const p = window as unknown as Picker;
  // Inside a frame (the hosted copy) the directory picker is refused, and the plain folder input must
  // be opened straight from the click, so it is used from the start.
  const framed = window.self !== window.top;
  if (p.showDirectoryPicker && !framed) {
    try {
      const handle = await p.showDirectoryPicker({ mode: 'read' });
      await readFolder(handle);
      await keep(handle);
      remembered = handle;
      scans.remembered = '';
      return true;
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') return false;
      // Not allowed here (a page inside a frame, as on the hosted copy): use the plain folder input.
    }
  }
  return pickFolderWithInput();
}

/** Pictures and PDFs picked one by one, on a tablet. Naming the kinds makes an iPad hand over a photo as a JPEG. */
function pickPages(): Promise<boolean> {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.multiple = true;
    input.accept = 'image/jpeg,image/png,application/pdf';
    input.onchange = () => {
      const list = [...(input.files ?? [])];
      const names = photoNames(list.map((f) => f.name), scans.paths);
      if (list.length) void addToCave('', new Map(list.map((f, i) => [names[i], f])));
      resolve(list.length > 0);
    };
    input.oncancel = () => resolve(false);
    openPicker(input);
  });
}

/**
 * The folder picker every browser has: a file input that takes a whole folder. It cannot be
 * remembered for next time, but it works where the directory picker is blocked.
 */
function pickFolderWithInput(): Promise<boolean> {
  const add = adding; // the input answers after the click handler has returned
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.multiple = true;
    input.setAttribute('webkitdirectory', '');
    input.onchange = () => {
      const list = [...(input.files ?? [])];
      if (!list.length) return resolve(false);
      const found = new Map<string, File>();
      let folder = '';
      for (const f of list) {
        const rel = (f as File & { webkitRelativePath?: string }).webkitRelativePath || f.name;
        const parts = rel.split('/');
        folder = parts.length > 1 ? parts[0] : folder;
        const inside = parts.length > 1 ? parts.slice(1).join('/') : rel; // paths are relative to the folder itself
        if (scanKind(inside)) found.set(inside, f);
      }
      if (add) void addToCave(folder || 'scans', found);
      else load(folder || 'scans', found);
      resolve(true);
    };
    input.oncancel = () => resolve(false);
    openPicker(input);
  });
}

/** Reads a dropped folder or file entry (and everything inside a folder) into `out`. */
async function walkEntry(entry: FileSystemEntry, prefix: string, out: Map<string, File>, budget: { n: number }) {
  if (budget.n <= 0) return;
  if (entry.isFile) {
    const path = `${prefix}${entry.name}`;
    if (!scanKind(path)) return;
    budget.n -= 1;
    out.set(path, await new Promise<File>((res, rej) => (entry as FileSystemFileEntry).file(res, rej)));
  } else if (entry.isDirectory && !entry.name.startsWith('.')) {
    const reader = (entry as FileSystemDirectoryEntry).createReader();
    for (;;) {
      const batch = await new Promise<FileSystemEntry[]>((res, rej) => reader.readEntries(res, rej));
      if (!batch.length) break;
      for (const child of batch) await walkEntry(child, `${prefix}${entry.name}/`, out, budget);
    }
  }
}

/**
 * Adds what was dropped on the panel to the cave: files, or a whole folder (its scans, at any depth, keeping
 * their folder paths under the folder's own name).
 */
export async function dropItems(items: DataTransferItemList): Promise<void> {
  const entries = [...items].map((i) => i.webkitGetAsEntry?.()).filter((e): e is FileSystemEntry => !!e);
  const folders = entries.filter((e) => e.isDirectory);
  const found = new Map<string, File>();
  if (folders.length === 1 && entries.length === 1) {
    // One folder dropped: its own name is the scans folder, so paths start inside it.
    const root = folders[0] as FileSystemDirectoryEntry;
    const reader = root.createReader();
    for (;;) {
      const batch = await new Promise<FileSystemEntry[]>((res, rej) => reader.readEntries(res, rej));
      if (!batch.length) break;
      for (const child of batch) await walkEntry(child, '', found, { n: 5000 });
    }
    await addToCave(root.name, found);
    return;
  }
  for (const e of entries) await walkEntry(e, '', found, { n: 5000 });
  await addToCave('', found);
}

async function readFolder(handle: DirHandle, home = false) {
  const found = new Map<string, File>();
  await walk(handle, '', found, { n: 5000 });
  load(handle.name, found, home);
}

/** Reads a folder the app already has a handle for (`home`: the open cave's own `scans/`), and remembers it for next time. */
export async function openHandle(handle: DirHandle, home = false): Promise<boolean> {
  try {
    await readFolder(handle, home);
    await keep(handle);
    remembered = handle;
    scans.remembered = '';
    return true;
  } catch {
    scans.message = 'The scans folder could not be read.';
    return false;
  }
}

/** Opens the folder remembered from last time (needs a click: the browser asks again before reading). */
export async function reopenRemembered(): Promise<boolean> {
  if (isDesktop() && rememberedRoot) {
    const ok = await openNative(rememberedRoot);
    if (ok) scans.remembered = '';
    return ok;
  }
  if (!remembered) return false;
  try {
    const ok = (await remembered.queryPermission?.({ mode: 'read' })) === 'granted' || (await remembered.requestPermission?.({ mode: 'read' })) === 'granted';
    if (!ok) return false;
    await readFolder(remembered);
    scans.remembered = '';
    return true;
  } catch {
    scans.message = 'The remembered folder could not be read.';
    return false;
  }
}

/**
 * Adds files dropped on the panel, or picked one by one (a browser that cannot open a folder), to the cave. A
 * file that arrived inside a folder keeps its folder path.
 */
export function addFiles(list: File[]) {
  const found = new Map<string, File>();
  for (const f of list) {
    const rel = (f as File & { webkitRelativePath?: string }).webkitRelativePath || f.name;
    if (scanKind(rel)) found.set(rel, f);
  }
  void addToCave('', found);
}

/** Puts a scan on show. */
export function select(path: string) {
  const f = files.get(path);
  if (isHidden(path) || (!f && !pages.list.some((p) => p.path === path))) return;
  forgetSelection();
  scans.selected = path;
  scans.kind = scanKind(path) ?? 'image';
  if (f) scans.url = URL.createObjectURL(f);
  else ensure(path); // a page of the cave not fetched yet: shown when it arrives
}

function forgetSelection() {
  if (scans.url) URL.revokeObjectURL(scans.url);
  scans.url = '';
  scans.selected = '';
}

/** A URL the map can load a scan from (made once per scan), or `null` when the scan is not in the open folder. */
export function mapUrl(path: string): string | null {
  const f = files.get(path);
  if (!f) {
    ensure(path); // a page of the cave not fetched yet
    return null;
  }
  let u = mapUrls.get(path);
  if (!u) {
    u = URL.createObjectURL(f);
    mapUrls.set(path, u);
  }
  return u;
}

const images = new Map<string, HTMLImageElement>();

/**
 * The picture of a scan for a 2D view to draw (made once per scan), or `null` while it loads or when
 * the scan is not in the open folder. `redraw` is called when it has loaded.
 */
export function scanImage(path: string, redraw: () => void): HTMLImageElement | null {
  let img = images.get(path);
  if (!img) {
    const url = mapUrl(path);
    if (!url) return null;
    img = new Image();
    img.onload = redraw;
    img.src = url;
    images.set(path, img);
  }
  return img.complete && img.naturalWidth > 0 ? img : null;
}

/** Counts cleaned pictures as they become ready, so a view that draws them can redraw (read it to follow). */
export const cleaned = $state({ ready: 0 });
type Clean = { canvas: HTMLCanvasElement | null; url: string | null; waiting: (() => void)[] };
/** The cleaned pictures, by page and by strength and ink colour. */
const cleanCache = new CleanCache<Clean>((c) => c.url && URL.revokeObjectURL(c.url), () => performance.now());
const cleanKey = (strength: number, inkCss: string): string => `${strength.toFixed(2)}|${inkCss}`;

/**
 * The page with "Clean paper" applied (scan-clean.ts): pencil and black ink in `inkCss`, paper and the printed grid
 * see-through. `null` while it is being made (in the background, so a view never stalls); `redraw` is called then.
 */
export function cleanScan(path: string, strength: number, inkCss: string, redraw?: () => void): HTMLCanvasElement | null {
  const key = cleanKey(strength, inkCss);
  const c = cleanCache.get(path, key);
  if (c) {
    if (!c.canvas && redraw && !c.waiting.includes(redraw)) c.waiting.push(redraw);
    return c.canvas;
  }
  const img = scanImage(path, () => {
    cleaned.ready++; // the picture arrived: whoever asks again starts cleaning it
    redraw?.();
  });
  if (!img) return null;
  const job: Clean = { canvas: null, url: null, waiting: redraw ? [redraw] : [] };
  cleanCache.set(path, key, job);
  setTimeout(() => {
    if (cleanCache.get(path, key) !== job) return; // the page was let go meanwhile
    const canvas = document.createElement('canvas');
    canvas.width = img.naturalWidth;
    canvas.height = img.naturalHeight;
    const g = canvas.getContext('2d', { willReadFrequently: true });
    if (!g) return;
    g.drawImage(img, 0, 0);
    const data = g.getImageData(0, 0, canvas.width, canvas.height);
    cleanPixels(data.data, canvas.width, canvas.height, strength, inkOf(inkCss));
    g.putImageData(data, 0, 0);
    job.canvas = canvas;
    cleaned.ready++;
    for (const f of job.waiting.splice(0)) f();
  }, 0);
  return null;
}

/** The cleaned page as a picture address (for the Map's 3D textures), or `null` while it is being made. */
export function cleanUrl(path: string, strength: number, inkCss: string): string | null {
  const canvas = cleanScan(path, strength, inkCss);
  if (!canvas) return null;
  const key = cleanKey(strength, inkCss);
  const c = cleanCache.get(path, key)!;
  if (c.url) return c.url;
  if (!c.waiting.length) {
    c.waiting.push(() => {}); // marks the address as on its way
    canvas.toBlob((blob) => {
      if (cleanCache.get(path, key) !== c || !blob) return;
      c.url = URL.createObjectURL(blob);
      c.waiting.length = 0;
      cleaned.ready++;
    }, 'image/png');
  }
  return null;
}

/**
 * The placed scans under a point of a 2D view (Profile, Cross Section), as scan pick ids, topmost (last drawn) first.
 * `at` is in the view's metres. An untrimmed scan whose picture has not loaded yet cannot be hit.
 */
export function scansUnder(placed: ScanPlacement[], view: string, at: [number, number]): string[] {
  const out: string[] = [];
  for (const p of [...placed].reverse()) {
    const img = images.get(p.path);
    const size = img && img.naturalWidth > 0 ? { w: img.naturalWidth, h: img.naturalHeight } : null;
    const outline = scanOutline(p, size);
    if (outline && insidePolygon(outline, at[0], at[1])) out.push(placedRef(p, view));
  }
  return out;
}

/** The outline of a placed scan in its view's metres (for drawing it picked), or null while its picture loads. */
export function placedOutline(p: ScanPlacement): [number, number][] | null {
  const img = images.get(p.path);
  return scanOutline(p, img && img.naturalWidth > 0 ? { w: img.naturalWidth, h: img.naturalHeight } : null);
}


/** True when the page is here to draw; a page of the cave not fetched yet starts coming (and `scans.fetched` says when). */
export const have = (path: string) => {
  if (isHidden(path)) return false; // hidden in CaveCAD: kept, but not drawn
  if (files.has(path)) return true;
  ensure(path);
  return false;
};

/** Folds (`closed`) or unfolds several tree folders at once. */
export function setFolders(folders: string[], closed: boolean) {
  const set = new Set(scans.collapsed);
  for (const f of folders) {
    if (closed) set.add(f);
    else set.delete(f);
  }
  scans.collapsed = [...set];
}

/** Folds or unfolds a tree folder. */
export function toggleFolder(path: string) {
  scans.collapsed = scans.collapsed.includes(path) ? scans.collapsed.filter((p) => p !== path) : [...scans.collapsed, path];
}

// Dev-only handle for tests and debugging in the browser console.
if (import.meta.env.DEV) (window as unknown as { __scans: unknown }).__scans = { addFiles, select, scans };

const ROOTS_KEY = 'cavecad.scans.roots';

function roots(): Record<string, string> {
  try {
    const raw = JSON.parse(localStorage.getItem(ROOTS_KEY) ?? 'null');
    if (raw && typeof raw === 'object') return raw;
  } catch {
    /* nothing saved */
  }
  return {};
}

/** Where the folder called `name` really lives on this computer, as the person told us (this browser only), or ''. */
export const realRoot = (name: string): string => roots()[name] ?? '';

/** Remembers where the folder called `name` lives. An empty path forgets it. */
export function setRealRoot(name: string, path: string) {
  const all = roots();
  if (path) all[name] = path;
  else delete all[name];
  try {
    localStorage.setItem(ROOTS_KEY, JSON.stringify(all));
  } catch {
    /* not remembered: private window */
  }
}

/**
 * Lets go of every page held in memory and forgets the folder: another cave is opening or started, or the cave is
 * closing (or a student is leaving a class: the teacher's pages must not stay). What is kept in this browser or on
 * the server stays there; the next cave's own pages come back with it.
 */
export function clearScans() {
  forgetSelection();
  for (const u of mapUrls.values()) URL.revokeObjectURL(u);
  mapUrls.clear();
  cleanCache.clear();
  files.clear();
  images.clear();
  fromServer.clear();
  fromLocal.clear();
  pendingLocal.clear();
  fromHome.clear();
  addedFrom.clear();
  goneFiles = NONE;
  localKey = '';
  shownLocalFor = '';
  pendingRoot = '';
  rootFor = '';
  if (isDesktop()) {
    scans.remembered = ''; // offered again, for the next cave, when it opens
    rememberedRoot = '';
  }
  scans.root = '';
  scans.paths = [];
  scans.shown = [];
  scans.off = [];
  scans.hidden = [];
  scans.folder = '';
  scans.message = '';
  scans.restored = false;
  scans.keptBytes = 0;
  scans.collapsed = [];
}

/** A page by its path, for sending to someone else. */
export const fileOf = (path: string): File | undefined => files.get(path);

/** Adds a page that arrived from another device (kept for this visit only: it is not a folder on this machine). */
export function addRemoteFile(path: string, file: File) {
  if (!scanKind(path) || isDerived(path)) return;
  files.set(path, file);
  if (!scans.paths.includes(path)) syncPaths();
  if (!scans.folder) scans.folder = 'from the host';
}
