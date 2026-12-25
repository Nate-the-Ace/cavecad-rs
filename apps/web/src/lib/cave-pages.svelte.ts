// The open cave's scanned pages, kept with the cave on the CaveCAD server: what is added in the Scans panel is
// uploaded, and every device of the owner, and everyone the cave is shared with, sees the same pages. A page is
// known by its path (the path trips link it by) and fetched the first time something shows it; this browser keeps
// a copy of each page it fetched, by its SHA-256, so it is fetched once. A cave that is not on the server (every
// cave of a free user, a member's cave with no room) keeps its pages in this browser instead (`onServer` says
// which; scans.svelte.ts and local-pages.ts do the local side).
import { engine, engineLoaded, loadEngine } from './engine';
import { can } from './can.svelte';
import { isSampleCave, room, serverAccess, signedIn, uploading } from './room.svelte';
import { cave as openCave } from './cave.svelte';
import { shelf } from './shelf.svelte';
import { MAX_PAGE_BYTES } from './local-pages';
import type { ServerAccess } from './room-client';
import { scanKind } from './scan-tree';
import { isNotePath } from './voice-files';
import { caveOnServer, serverGroup } from './server-files';

/** One page on the server. */
export type CavePage = { path: string; sha: string; size: number; type: string; addedAt: number };

/** The largest page the server (and this browser, for a local cave) takes. */
export { MAX_PAGE_BYTES };


/**
 * True when the open cave's pages are kept on the CaveCAD server: a member's cave that has a room, or that is being
 * put there now (a signed-in member's own caves all are). Anything else is a local cave: its pages are kept in this
 * browser with the cave.
 */
export function onServer(): boolean {
  return caveOnServer({ server: can('server'), loaded: engineLoaded(), roomId: engine.roomId, signedIn: signedIn(), sample: isSampleCave() });
}

/** A local cave that cannot keep pages: a sample not yet changed into the person's own copy on the shelf. */
const localSample = (): boolean => !shelf.currentId && (!!shelf.sample || isSampleCave());

export const pages = $state({
  /** The cave whose pages are listed (its room id), or ''. */
  cave: '',
  /** The pages on the server, by path. */
  list: [] as CavePage[],
  /** The cave's station photos on the server (files at `images/<id>.<ext>`), by path. */
  photos: [] as CavePage[],
  /** The cave's voice-note recordings on the server (files at `audio/<id>.<ext>`), by path. */
  notes: [] as CavePage[],
  /** Pages uploaded so far and in all, while an upload runs. */
  sent: 0,
  total: 0,
  /** Why the last upload, listing or removal did not work, or ''. */
  problem: '',
});

const sample = (what: string) => `Sample caves can’t keep ${what}. Start or open your own cave, then add them.`;

/** Why `what` (scans, photos) cannot be added to the open cave right now, or '' when they can. */
export function cannotAdd(what = 'scans'): string {
  if (!openCave.hasCave) return `Open or start a cave first: ${what} are kept with a cave.`;
  // A local cave (always, for a free user): the files are kept in this browser, and nothing here mentions the server.
  if (!onServer()) return localSample() ? sample(what) : '';
  if (!signedIn()) return `Sign in to add ${what}: they are kept with the cave on the CaveCAD server.`;
  if (isSampleCave()) return sample(what);
  if (room.role === 'watcher') return `You can look at this cave’s ${what} but not add them.`;
  if (room.status === 'error') return `This cave is not syncing, so ${what} cannot be added to it now.`;
  if (!engine.roomId()) {
    if (room.status === 'offline') return `Can’t reach the CaveCAD server, so ${what} can’t be added yet. Try again once it shows Synced.`;
    return 'This cave is still being put on the CaveCAD server. Try again in a moment.';
  }
  return '';
}

/**
 * Waits (up to `ms`) for the open cave to be on the server, when the only thing in the way is that it is still
 * being put there. Gives back what `cannotAdd` says after waiting.
 */
export async function waitUntilAddable(ms = 20_000, what = 'scans'): Promise<string> {
  const end = Date.now() + ms;
  for (;;) {
    const no = cannotAdd(what);
    if (!no || !onServer() || engine.roomId() || Date.now() >= end) return no; // a local cave never waits
    if (!signedIn() || isSampleCave() || !openCave.hasCave || room.status === 'error' || room.role === 'watcher') return no;
    await new Promise((r) => setTimeout(r, 400));
  }
}

const pathOf = (cave: string, path: string) => `/api/caves/${cave}/scans?path=${encodeURIComponent(path)}`;
const headersOf = (a: ServerAccess, type?: string): Record<string, string> => ({ ...(type ? { 'Content-Type': type } : {}), 'X-Cave-Device': a.device.id, ...(a.headers?.() ?? {}) });

/** Reads the open cave's pages from the server again. */
export async function refreshPages(): Promise<void> {
  // Effects in the Map and the Scans panel call this on the first frame, before the engine has started: asking the engine
  // which cave is open then throws (the wasm module is not there yet). Wait for it.
  await loadEngine();
  const cave = engine.roomId();
  if (!cave) {
    pages.cave = '';
    pages.list = [];
    pages.photos = [];
    pages.notes = [];
    return;
  }
  const a = await serverAccess();
  if (!a) return;
  try {
    const res = await a.fetch(`${a.base}/api/caves/${cave}/scans`, { headers: headersOf(a), credentials: 'same-origin' });
    if (!res.ok) return; // a cave not on the server yet: no pages
    const got = (await res.json()) as { scans: CavePage[] };
    if (engine.roomId() !== cave) return; // another cave opened meanwhile
    pages.cave = cave;
    // photos, clips (with their track and depth) and voice notes share the route, never the Scans list
    pages.list = got.scans.filter((s) => serverGroup(s.path) === 'list');
    pages.photos = got.scans.filter((s) => serverGroup(s.path) === 'photos');
    pages.notes = got.scans.filter((s) => serverGroup(s.path) === 'notes');
  } catch {
    // offline: the list stays as it was
  }
}

/**
 * Uploads pages to the open cave (`path` → file), three at a time, keeping the folder paths. Gives back the paths
 * kept; the rest are named in `pages.problem`.
 */
export async function uploadPages(found: Map<string, File>): Promise<string[]> {
  const no = await waitUntilAddable();
  if (no) {
    pages.problem = no;
    return [];
  }
  const cave = engine.roomId();
  const a = await serverAccess();
  if (!a) {
    pages.problem = can('server') ? 'Sign in to add scans: they are kept with the cave on the CaveCAD server.' : 'Scans cannot be added to this cave here.';
    return [];
  }
  const todo = [...found].filter(([p]) => scanKind(p));
  const tooBig = todo.filter(([, f]) => f.size > MAX_PAGE_BYTES).map(([p]) => p);
  const queue = todo.filter(([, f]) => f.size <= MAX_PAGE_BYTES);
  pages.problem = '';
  pages.sent = 0;
  pages.total = queue.length;
  const kept: string[] = [];
  const failed: string[] = [];
  const one = async () => {
    for (let next = queue.shift(); next; next = queue.shift()) {
      const [path, file] = next;
      try {
        const res = await a.fetch(a.base + pathOf(cave, path), { method: 'PUT', headers: headersOf(a, 'application/octet-stream'), body: file, credentials: 'same-origin' });
        if (!res.ok) throw new Error(String(res.status));
        const got = (await res.json()) as { scan: CavePage };
        await keepLocal(got.scan.sha, file); // no need to fetch back what was just sent
        kept.push(path);
      } catch {
        failed.push(path);
      }
      pages.sent += 1;
    }
  };
  await uploading(() => Promise.all([one(), one(), one()]));
  pages.total = 0;
  const said: string[] = [];
  if (failed.length) said.push(`${failed.length} page${failed.length === 1 ? '' : 's'} could not be uploaded (${failed.slice(0, 3).join(', ')}${failed.length > 3 ? '…' : ''}). Add them again to retry.`);
  if (tooBig.length) said.push(`${tooBig.length} file${tooBig.length === 1 ? ' is' : 's are'} over 25 MB and ${tooBig.length === 1 ? 'was' : 'were'} not added (${tooBig.slice(0, 3).join(', ')}).`);
  pages.problem = said.join(' ');
  await refreshPages();
  return kept;
}

/**
 * Deletes pages of the open cave from the server, for everyone it is shared with, three at a time. Gives back the paths
 * that are off it now (a page that was already gone counts), and why any other is not.
 */
export async function deleteServerPages(paths: string[]): Promise<{ gone: string[]; problem: string }> {
  const cave = engine.roomId();
  const a = await serverAccess();
  if (!cave || !a) return { gone: [], problem: 'Sign in to delete this cave’s scans.' };
  const queue = [...paths];
  const gone: string[] = [];
  let problem = '';
  const one = async () => {
    for (let path = queue.shift(); path !== undefined; path = queue.shift()) {
      try {
        const res = await a.fetch(a.base + pathOf(cave, path), { method: 'DELETE', headers: headersOf(a, 'application/json'), credentials: 'same-origin' });
        if (res.ok || res.status === 404) gone.push(path);
        else problem = res.status === 403 ? 'You can look at this cave’s scans but not delete them.' : 'The CaveCAD server could not delete them. Try again in a moment.';
      } catch {
        problem = 'Can’t reach the CaveCAD server. Check you are online, then try again.';
      }
    }
  };
  await Promise.all([one(), one(), one()]);
  await refreshPages();
  return { gone, problem };
}

/**
 * Keeps one file with a cave on the server at `path` (a photo under `images/`, a voice note under `audio/`): the open cave,
 * or the cave with server id `room` (an upload that waited for the network). The kept page, or null.
 */
export async function putPage(path: string, file: Blob, room = ''): Promise<CavePage | null> {
  const cave = room || engine.roomId();
  const a = await serverAccess();
  if (!cave || !a) return null;
  return uploading(async () => {
    try {
      const res = await a.fetch(a.base + pathOf(cave, path), { method: 'PUT', headers: headersOf(a, 'application/octet-stream'), body: file, credentials: 'same-origin' });
      if (!res.ok) return null;
      const got = (await res.json()) as { scan: CavePage };
      await keepLocal(got.scan.sha, file);
      if (room && cave !== pages.cave) return got.scan; // another cave than the one listed: its list is read when it opens
      if (isNotePath(got.scan.path)) pages.notes = [...pages.notes.filter((p) => p.path !== got.scan.path), got.scan];
      else pages.photos = [...pages.photos.filter((p) => p.path !== got.scan.path), got.scan];
      return got.scan;
    } catch {
      return null;
    }
  });
}

// This browser's copies of fetched pages, by SHA-256 (the private storage the page can always write).
async function cacheDir(): Promise<FileSystemDirectoryHandle | null> {
  try {
    return await (await navigator.storage.getDirectory()).getDirectoryHandle('cave-pages', { create: true });
  } catch {
    return null;
  }
}
async function keepLocal(sha: string, file: Blob): Promise<void> {
  try {
    const dir = await cacheDir();
    if (!dir) return;
    const w = await (await dir.getFileHandle(sha, { create: true })).createWritable();
    await w.write(file);
    await w.close();
  } catch {
    // no room: the page is fetched again next time
  }
}

/** A page's picture: this browser's copy, else fetched from the server (and kept). Null when it cannot be had. */
export async function fetchPage(page: CavePage): Promise<File | null> {
  const name = page.path.slice(page.path.lastIndexOf('/') + 1);
  try {
    const dir = await cacheDir();
    const got = await (await dir?.getFileHandle(page.sha))?.getFile();
    if (got && got.size === page.size) return new File([got], name, { type: page.type });
  } catch {
    // not kept here yet
  }
  const cave = pages.cave;
  const a = await serverAccess();
  if (!cave || !a) return null;
  try {
    const res = await a.fetch(`${a.base}/api/caves/${cave}/scans/${page.sha}`, { headers: headersOf(a), credentials: 'same-origin' });
    if (!res.ok) return null;
    const blob = await res.blob();
    await keepLocal(page.sha, blob);
    return new File([blob], name, { type: page.type });
  } catch {
    return null;
  }
}
