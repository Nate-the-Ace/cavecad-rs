// The Scans panel's list: a page is under the one trip it is listed under, or, with no trip, in its folder (Nathan,
// 2026-12-31). Engine-free: tests/scanlist.check.ts.
import { filesUnder, treeRows } from './scan-tree.ts';

export interface ListTrip { id: string; name: string }
export interface PageTrip { path: string; trips: string[]; home: string | null }
export interface ListRow {
  kind: 'trip' | 'folder' | 'file';
  /** `trip:<id>`, a folder's path or a page's path. */
  path: string;
  name: string;
  depth: number;
  /** Pages in it, and how many are complete. */
  count: number;
  done: number;
  collapsed: boolean;
  /** Under a trip: the folder the page is in, since pages of different folders share names. */
  folder: string;
}
export interface ListInput {
  pages: string[];
  trips: ListTrip[];
  of: PageTrip[];
  done: ReadonlySet<string>;
  shut: ReadonlySet<string>;
  find: string;
  hideDone: boolean;
  /** The page on show. */
  on: string;
}

const base = (p: string) => p.slice(p.lastIndexOf('/') + 1);
const folderOf = (p: string) => p.slice(0, Math.max(0, p.lastIndexOf('/')));

export function listRows(o: ListInput): ListRow[] {
  const by = new Map(o.of.map((p) => [p.path, p]));
  const name = new Map(o.trips.map((t) => [t.id, t.name]));
  const home = (p: string) => { const h = by.get(p)?.home ?? ''; return h && name.has(h) ? h : ''; };
  const find = o.find.trim().toLowerCase();
  const hit = (p: string) => !find || p.toLowerCase().includes(find) || (by.get(p)?.trips ?? []).some((t) => name.get(t)?.toLowerCase().includes(find));
  const all = o.pages.filter(hit);
  const shown = all.filter((p) => !o.hideDone || p === o.on || !o.done.has(p));
  const doneIn = (l: string[]) => l.filter((p) => o.done.has(p)).length;
  const shut = (id: string) => !find && o.shut.has(id);
  const file = (path: string, depth: number, folder: string): ListRow => ({ kind: 'file', path, name: base(path), depth, count: 1, done: o.done.has(path) ? 1 : 0, collapsed: false, folder });
  const out: ListRow[] = [];
  for (const t of o.trips) {
    const pages = shown.filter((p) => home(p) === t.id);
    if (!pages.length) continue;
    const whole = all.filter((p) => home(p) === t.id);
    const id = `trip:${t.id}`;
    out.push({ kind: 'trip', path: id, name: t.name, depth: 0, count: whole.length, done: doneIn(whole), collapsed: shut(id), folder: '' });
    if (!shut(id)) out.push(...pages.map((p) => file(p, 1, folderOf(p))));
  }
  const loose = all.filter((p) => !home(p));
  for (const r of treeRows(shown.filter((p) => !home(p)), find ? new Set() : o.shut)) {
    if (r.kind === 'file') out.push(file(r.path, r.depth, ''));
    else {
      const whole = filesUnder(loose, r.path);
      out.push({ kind: 'folder', path: r.path, name: r.name, depth: r.depth, count: whole.length, done: doneIn(whole), collapsed: shut(r.path), folder: '' });
    }
  }
  return out;
}

/** The pages in the order they are on screen. */
export const fileOrder = (rows: ListRow[]): string[] => rows.filter((r) => r.kind === 'file').map((r) => r.path);

/** The page to turn to after `from` is complete: the next that is not, going round; '' when all are. */
export function nextUnfinished(order: string[], done: ReadonlySet<string>, from: string): string {
  const at = order.indexOf(from);
  return [...order.slice(at + 1), ...order.slice(0, Math.max(0, at))].find((p) => !done.has(p)) ?? '';
}
