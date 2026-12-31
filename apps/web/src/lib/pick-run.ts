// Which things are picked, as rules the views and the lists share (spec 2026-12-14-trips-scans-registry decisions 7, 8
// and 21). A trip, a trip member, a scan page, a viewframe, a section grid, a sheet or a layer is picked only among its own kind
// (spec 2026-12-14-sheets-frames-registry decision 9): picking one lets go of everything else, and Shift/Ctrl adds only others of that kind (a mix would share no setting). Stations, legs, splays, placed
// scans, photos, voice notes and measurements mix as before. Engine-free: tests/pickrun.check.ts.

/** One picked thing. */
export interface Pick {
  kind: string;
  id: string;
}

/** Kinds picked only among themselves. */
export const OWN_KINDS: readonly string[] = ['trip', 'member', 'scanpage', 'viewframe', 'sectiongrid', 'sheet', 'layer'];
/** Kinds that can be picked several at a time. */
const MULTI: readonly string[] = ['station', 'leg', 'splay', 'scan', 'photo', 'voice', 'measure', ...OWN_KINDS];

/** The picks after `kind`/`id` is added (or taken out again), or null when that kind is always picked alone (a halo). */
export function toggledPicks(picks: Pick[], kind: string, id: string): Pick[] | null {
  if (!MULTI.includes(kind)) return null;
  const own = OWN_KINDS.includes(kind);
  const base = picks.filter((p) => (own ? p.kind === kind : MULTI.includes(p.kind) && !OWN_KINDS.includes(p.kind)));
  const has = base.some((p) => p.kind === kind && p.id === id);
  return has ? base.filter((p) => !(p.kind === kind && p.id === id)) : [...base, { kind, id }];
}

/** Shift-click in a list: the ids from `anchor` to `to` in list order (just `to` when the anchor is not in it; none when `to` is not). */
export function runBetween(order: string[], anchor: string, to: string): string[] {
  const a = order.indexOf(anchor);
  const b = order.indexOf(to);
  if (b < 0) return [];
  if (a < 0) return [to];
  return order.slice(Math.min(a, b), Math.max(a, b) + 1);
}

/** A click on `id` in a list of `kind`: plain picks it alone, Shift the run from `anchor`, Ctrl/⌘ adds or drops it. */
export function listClick(picks: Pick[], kind: string, order: string[], anchor: string, id: string, mods: { shift: boolean; toggle: boolean }): Pick[] {
  if (mods.shift) return runBetween(order, anchor, id).map((x) => ({ kind, id: x }));
  if (mods.toggle) return toggledPicks(picks, kind, id) ?? [{ kind, id }];
  return [{ kind, id }];
}

/** What a right-click on `id` in a list of `kind` acts on: everything picked there, in list order, when `id` is picked; else `id` alone. */
export function menuIds(picks: Pick[], kind: string, order: string[], id: string): string[] {
  const picked = new Set(picks.filter((p) => p.kind === kind).map((p) => p.id));
  return picked.has(id) ? order.filter((x) => picked.has(x)) : [id];
}

/**
 * Whether a tap lets go of what is selected (a touch screen has no Escape; Nathan, 2026-12-31): a tap on nothing does, and
 * so does one on a placed scan alone, which lies under everything and would otherwise be picked instead. With only scans
 * picked, a tap on a scan adds it or takes it out as before. `under`: the keys under the tap, `scan:...` for a scan.
 */
export function tapLetsGo(under: readonly string[], picks: readonly Pick[], lines: number): boolean {
  if (!under.length) return true;
  if (!under.every((k) => k.startsWith('scan:'))) return false;
  return lines > 0 || picks.some((p) => p.kind !== 'scan');
}
