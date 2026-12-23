// The desktop app's Caves folder (spec docs/superpowers/specs/2026-12-23-caves-folder-design.md): one folder on disk
// that holds every cave. New cave goes there without asking; the shelf lists every cave folder in it by itself; changing
// it offers to move the caves. Desktop computer only (not the iPad, not a browser: a browser never learns a real path).
// Device settings in localStorage, not the account: a path means nothing on another computer.
import { isDesktop, defaultCavesFolderNative, folderExistsNative, listCavesNative, makeFolderNative, moveCavesNative, pickCavesFolderNative, readCaveNative } from './desktop';
import { isIOS } from './deliver-file';
import { keepFromFolder, onForget, onShelfLoaded, setRecordHome, shelf } from './shelf.svelte';
import { currentHome, setHome } from './cavefolder.svelte';

const KEY = 'cavecad.cavesFolder';
const ASK_KEY = 'cavecad.cavesFolder.ask';
const SKIP_KEY = 'cavecad.cavesFolder.skip';

function read(key: string): string {
  try {
    return localStorage.getItem(key) ?? '';
  } catch {
    return '';
  }
}
function write(key: string, value: string | null) {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    /* not remembered */
  }
}

/** The Caves folder as the app shows it. */
export const cavesFolder = $state({
  /** Its path ('' while none is set). */
  path: read(KEY),
  /** Ask where each new cave goes instead of using the folder. */
  ask: read(ASK_KEY) === '1',
  /** False when the folder is set but not there (a drive unplugged); checked by `checkCavesFolder`. */
  present: true,
});

/** True where there is a Caves folder at all: the desktop app on a computer. */
export const hasCavesFolder = (): boolean => isDesktop() && !isIOS();

/** Same folder, whatever the trailing separator and (on macOS and Windows) the case. */
export function samePath(a: string, b: string): boolean {
  const norm = (p: string) => p.replace(/[\\/]+$/, '').toLowerCase();
  return norm(a) === norm(b);
}

/** True when `path` is a folder directly or deeper inside `root`. */
export function isInside(path: string, root: string): boolean {
  if (!root) return false;
  const r = root.replace(/[\\/]+$/, '').toLowerCase();
  const p = path.toLowerCase();
  return p.startsWith(`${r}/`) || p.startsWith(`${r}\\`);
}

/** Sets the Caves folder (made when missing). */
export async function setCavesFolder(path: string): Promise<void> {
  await makeFolderNative(path);
  cavesFolder.path = path;
  cavesFolder.present = true;
  write(KEY, path);
}

/** Switches asking where each new cave goes. */
export function setAskEachTime(on: boolean): void {
  cavesFolder.ask = on;
  write(ASK_KEY, on ? '1' : null);
}

/** Looks whether the Caves folder is still there. */
export async function checkCavesFolder(): Promise<boolean> {
  if (!hasCavesFolder() || !cavesFolder.path) return (cavesFolder.present = true);
  cavesFolder.present = await folderExistsNative(cavesFolder.path).catch(() => false);
  return cavesFolder.present;
}

/** The folder proposed the first time: `Documents/CaveCAD`. */
export const proposedCavesFolder = (): Promise<string | null> => defaultCavesFolderNative().catch(() => null);

/** Asks for a folder, starting at `start`. `null` if cancelled. */
export const pickFolder = (start: string | null): Promise<string | null> => pickCavesFolderNative(start);

/** Makes the Caves folder again where it was (after a drive came back under the same name, or it was removed). */
export async function makeAgain(): Promise<void> {
  if (cavesFolder.path) await setCavesFolder(cavesFolder.path);
}

function skipped(): string[] {
  try {
    const v = JSON.parse(read(SKIP_KEY) || '[]');
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : [];
  } catch {
    return [];
  }
}

let syncing = false;
/** Adds every cave folder in the Caves folder that the shelf does not know yet. Quiet: a failure is only logged. */
export async function syncCavesFolder(): Promise<number> {
  if (!hasCavesFolder() || !cavesFolder.path || syncing) return 0;
  syncing = true;
  let added = 0;
  try {
    if (!(await checkCavesFolder())) return 0;
    const found = await listCavesNative(cavesFolder.path);
    const skip = skipped();
    for (const c of found) {
      if (skip.some((s) => samePath(s, c.folder))) continue;
      if (shelf.records.some((r) => r.home?.path && samePath(r.home.path, c.folder))) continue;
      try {
        const bytes = new Uint8Array(await readCaveNative(c.folder, c.file));
        await keepFromFolder(c.name, bytes, { path: c.folder, file: c.file });
        added++;
      } catch (e) {
        console.warn('caves folder: could not read', c.folder, e);
      }
    }
  } catch (e) {
    console.warn('caves folder: could not list', cavesFolder.path, e);
  } finally {
    syncing = false;
  }
  return added;
}

/** How many caves the folder at `root` holds (0 when it cannot be read). */
export const cavesIn = async (root: string): Promise<number> => (await listCavesNative(root).catch(() => [])).length;

/**
 * Moves the caves in `from` into the Caves folder and points their shelf records (and the open cave) at the new place.
 * Gives back how many moved and the ones left where they were, with why.
 */
export async function moveCaves(from: string): Promise<{ moved: number; left: [string, string][] }> {
  const r = await moveCavesNative(from, cavesFolder.path);
  for (const [was, now] of r.moved) {
    for (const rec of shelf.records.filter((x) => x.home?.path && samePath(x.home.path, was))) {
      await setRecordHome(rec.id, { kind: 'path', path: now, file: rec.home!.file, label: now });
    }
    const open = currentHome();
    if (open?.kind === 'path' && samePath(open.path, was)) setHome({ ...open, path: now, label: now });
  }
  return { moved: r.moved.length, left: r.left };
}

onShelfLoaded(async () => void (await syncCavesFolder()));
// a cave in the Caves folder taken off the shelf stays off (the folder on disk is not touched)
onForget((rec) => {
  const p = rec.home?.path;
  if (!p || !isInside(p, cavesFolder.path)) return;
  const list = skipped();
  if (!list.some((s) => samePath(s, p))) write(SKIP_KEY, JSON.stringify([...list, p]));
});
