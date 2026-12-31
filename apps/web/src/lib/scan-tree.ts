// The scans folder as a tree: which files are scans, and the rows a tree shows. Pure, so it is
// checked without a browser. Paths are relative to the scans folder with `/` between folders.

export type ScanKind = 'image' | 'pdf';

const IMAGE = /\.(png|jpe?g|webp|gif|bmp|svg|avif)$/i;
const PDF = /\.pdf$/i;

/** What a path is as a scan, or `null` when it is not one (or is junk the system leaves about). */
export function scanKind(path: string): ScanKind | null {
  const parts = path.split('/');
  if (parts.some((p) => p.startsWith('.') || p === '__MACOSX')) return null;
  if (IMAGE.test(path)) return 'image';
  if (PDF.test(path)) return 'pdf';
  return null;
}

/**
 * A page that belongs to the views, not to the person's own scans: anything inside a folder called
 * `Trimmed` (case does not matter), where trimmed pages are kept for the Map, Profile and Cross
 * Section to draw. The Scans panel does not list, count or mark them.
 */
export function isDerived(path: string): boolean {
  return path.split('/').slice(0, -1).some((d) => d.toLowerCase() === 'trimmed');
}

export interface TreeRow {
  kind: 'folder' | 'file';
  /** Folder or file path. */
  path: string;
  name: string;
  depth: number;
  /** Folders: how many scans are inside, all levels. */
  count: number;
  collapsed: boolean;
}

const natural = (a: string, b: string) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' });

/**
 * The rows to show: folders first (then files) at each level, names in the order a person reads
 * them (`p2` before `p10`), a collapsed folder hiding everything under it.
 */
export function treeRows(paths: string[], collapsed: ReadonlySet<string>, filter = ''): TreeRow[] {
  const q = filter.trim().toLowerCase();
  const scans = paths.filter((p) => scanKind(p) && !isDerived(p) && (!q || p.toLowerCase().includes(q)));
  type Node = { folders: Map<string, Node>; files: string[] };
  const root: Node = { folders: new Map(), files: [] };
  for (const p of scans) {
    const parts = p.split('/');
    let node = root;
    for (const d of parts.slice(0, -1)) {
      if (!node.folders.has(d)) node.folders.set(d, { folders: new Map(), files: [] });
      node = node.folders.get(d)!;
    }
    node.files.push(p);
  }
  const total = (n: Node): number => n.files.length + [...n.folders.values()].reduce((s, f) => s + total(f), 0);
  const rows: TreeRow[] = [];
  const walk = (node: Node, prefix: string, depth: number) => {
    for (const name of [...node.folders.keys()].sort(natural)) {
      const path = prefix + name;
      const child = node.folders.get(name)!;
      const closed = collapsed.has(path);
      rows.push({ kind: 'folder', path, name, depth, count: total(child), collapsed: closed });
      if (!closed) walk(child, path + '/', depth + 1);
    }
    for (const p of [...node.files].sort(natural)) rows.push({ kind: 'file', path: p, name: p.slice(p.lastIndexOf('/') + 1), depth, count: 0, collapsed: false });
  };
  walk(root, '', 0);
  return rows;
}

/** The scans inside a folder (all levels), as paths. */
export function filesUnder(paths: string[], folder: string): string[] {
  const prefix = folder + '/';
  return paths.filter((p) => p.startsWith(prefix) && scanKind(p) && !isDerived(p));
}

/** How many of `paths` are in `done`. */
export function countDone(paths: string[], done: ReadonlySet<string>): number {
  return paths.reduce((n, p) => n + (done.has(p) ? 1 : 0), 0);
}

/** Drops complete scans, and folders with nothing left in them, from the rows (to see what still needs attention). */
export function withoutComplete(rows: TreeRow[], done: ReadonlySet<string>, all: string[]): TreeRow[] {
  return rows.filter((r) => {
    if (r.kind === 'file') return !done.has(r.path);
    const inside = filesUnder(all, r.path);
    return inside.length === 0 || countDone(inside, done) < inside.length;
  });
}

/** Every folder path among `paths` (all levels), optionally only those at or under `under`. */
export function foldersOf(paths: string[], under = ''): string[] {
  const out = new Set<string>();
  for (const p of paths) {
    if (!scanKind(p) || isDerived(p)) continue;
    const parts = p.split('/').slice(0, -1);
    for (let i = 1; i <= parts.length; i++) out.add(parts.slice(0, i).join('/'));
  }
  const prefix = under ? under + '/' : '';
  return [...out].filter((f) => !under || f === under || f.startsWith(prefix)).sort();
}

/** A page path as the cave keeps it (how the engine hands back hidden pages): `/` between folders, no empty parts. */
export const pageKey = (path: string): string => path.trim().replace(/\\/g, '/').split('/').filter(Boolean).join('/');

/** The page a path names: a second, third... sketch on a page is `<page>|#<n>`, and belongs to that page. */
export function pageOf(path: string): string {
  const m = /^(.+)\|#(\d+)$/.exec(path);
  return m && +m[2] >= 2 && +m[2] <= 50 ? m[1] : path;
}

/**
 * True when the page (or a sketch on it) is hidden in CaveCAD. Hiding only takes a page out of sight: the page, its
 * trip links, matches, outline and look are all kept, and showing it again brings it back as it was.
 */
export function isHiddenPage(path: string, hidden: ReadonlySet<string>): boolean {
  if (!hidden.size) return false;
  const k = pageKey(pageOf(path));
  return hidden.has(k) || folderOff(k, hidden) !== '';
}

/** The outermost folder over a page that was taken out of Scans (kept in the hidden set as `<folder>/`), or ''. */
export function folderOff(path: string, hidden: ReadonlySet<string>): string {
  for (let i = path.indexOf('/'); i >= 0; i = path.indexOf('/', i + 1)) if (hidden.has(path.slice(0, i + 1))) return path.slice(0, i);
  return '';
}

/** A page as the Scan folders window counts it. */
export interface HeldPage {
  path: string;
  size: number;
  /** Its file is on this computer. */
  here: boolean;
  server: boolean;
}

/** One line of the Scan folders window: a folder that holds pages, or one taken out of Scans (with all that is in it). */
export interface ScanFolder {
  /** '' for pages in no folder. */
  path: string;
  pages: string[];
  size: number;
  here: number;
  server: number;
  off: boolean;
}

/** The folders pages are in, in reading order. A folder taken out of Scans is one line, whatever is inside it, and stays listed when empty. */
export function scanFolders(pages: readonly HeldPage[], off: readonly string[]): ScanFolder[] {
  const marks = new Set(off.map((f) => `${f}/`));
  const out = new Map<string, ScanFolder>();
  const at = (path: string, isOff: boolean): ScanFolder => {
    let f = out.get(path);
    if (!f) out.set(path, (f = { path, pages: [], size: 0, here: 0, server: 0, off: isOff }));
    return f;
  };
  for (const f of off) if (!folderOff(f, marks)) at(f, true);
  for (const p of pages) {
    const k = pageKey(p.path);
    const over = folderOff(k, marks);
    const f = at(over || k.slice(0, Math.max(0, k.lastIndexOf('/'))), !!over);
    f.pages.push(p.path);
    f.size += p.size;
    if (p.here) f.here += 1;
    if (p.server) f.server += 1;
  }
  return [...out.values()].sort((a, b) => natural(a.path, b.path));
}

/** The pages that are not hidden, in the order given. */
export function shownPages(paths: string[], hidden: ReadonlySet<string>): string[] {
  return hidden.size ? paths.filter((p) => !isHiddenPage(p, hidden)) : paths;
}

/**
 * The names pictures picked on a tablet are added under. An iPad calls every photo it has just taken `image.jpg`, so
 * each of those gets a number of its own (`Photo 1.jpg`); otherwise the second would take the first one's place.
 * `taken`: the pages already there.
 */
export function photoNames(names: readonly string[], taken: readonly string[]): string[] {
  const used = new Set([...taken, ...names].map((n) => n.toLowerCase()));
  let n = 0;
  return names.map((name) => {
    const ext = /^image\.(jpe?g|png)$/i.exec(name)?.[1];
    if (!ext) return name;
    do n += 1;
    while (used.has(`photo ${n}.${ext}`.toLowerCase()));
    return `Photo ${n}.${ext}`;
  });
}
