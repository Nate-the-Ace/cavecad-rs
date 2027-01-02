// How the Cave Shelf's window lists caves: the order, the facts about one, and the little pictures of its survey. Pure;
// checked in tests/shelfview.check.ts.
import type { CaveSummary } from './engine';

/** Pictures or a list, and in which order: a device setting. */
export interface ShelfView {
  view: 'pictures' | 'list';
  sort: 'saved' | 'name' | 'length';
  /** Pictures across; 0: as many as fit at the usual size. */
  columns: number;
}
export const SORTS: [ShelfView['sort'], string][] = [['saved', 'Last saved'], ['name', 'Name'], ['length', 'Length']];

/** Reads the kept setting; anything else is pictures, last saved first. */
export function readShelfView(text: string | null): ShelfView {
  let v: Partial<ShelfView> | null = null;
  try {
    v = text ? (JSON.parse(text) as Partial<ShelfView>) : null;
  } catch {
    /* the usual view */
  }
  return { view: v?.view === 'list' ? 'list' : 'pictures', sort: SORTS.some(([k]) => k === v?.sort) ? v!.sort! : 'saved', columns: Number.isInteger(v?.columns) && v!.columns! >= 2 && v!.columns! <= 8 ? v!.columns! : 0 };
}

/** The narrowest a picture may be. */
export const TILE_MIN = 150;
/** One more picture across than the `now` on screen, as far as `width` holds; then round to two. */
export const nextColumns = (now: number, width: number): number => (now < 2 || now >= Math.min(8, Math.floor(width / TILE_MIN)) ? 2 : now + 1);
/** The grid's columns; a window too narrow for that many shows fewer. */
export const columnsStyle = (n: number): string | undefined => (n ? `repeat(auto-fill, minmax(max(${TILE_MIN}px, calc(100% / ${n} - 0.5px)), 1fr))` : undefined);

/** Favourites first, then in the chosen order. */
export function ordered<T extends { name: string; star: boolean | null; when: number; summary: CaveSummary | null }>(list: T[], sort: ShelfView['sort']): T[] {
  const name = (a: T, b: T) => a.name.localeCompare(b.name, undefined, { numeric: true });
  const by = sort === 'name' ? name : sort === 'length' ? (a: T, b: T) => (b.summary?.length_m ?? 0) - (a.summary?.length_m ?? 0) : (a: T, b: T) => b.when - a.when;
  return [...list].sort((a, b) => Number(!!b.star) - Number(!!a.star) || by(a, b) || name(a, b));
}

/** The facts about a cave, in the order they are read; none for a cave with nothing surveyed. */
export function factsOf(s: CaveSummary, length: (m: number) => string, volume = ''): [string, string][] {
  if (s.empty) return [];
  return [
    ['Surveyed', length(s.length_m)],
    ['Stations', String(s.stations)],
    ['Trips', String(s.trips.length)],
    ...(s.depth_m !== null && s.depth_m > 0 ? ([['Depth', length(s.depth_m)]] as [string, string][]) : []),
    ['Worst loop', s.worst_percent === null ? 'No loops' : `${s.worst_percent.toFixed(1)}% off`],
    ...(volume ? ([['Void', volume]] as [string, string][]) : []),
  ];
}

/** Whether a summary can be drawn (one kept before the shelf had pictures cannot, until it is worked out again). */
export const drawable = (s: CaveSummary | null): boolean => !!s && s.trips.some((t) => t.lines?.length);

/** A picture of a cave `w` by `h`: its lines, one trip's apart from the rest, and its open ends. */
export interface Lines {
  box: string;
  /** Drawing units to a pixel. */
  k: number;
  /** Seen from above (a pit is drawn from the side). */
  above: boolean;
  rest: string;
  lit: string;
  ends: [number, number][];
}

/**
 * Draws a cave from above, or from the side when it is deeper than it is wide: from above, a pit is only a dot. `trip` (its
 * place in the list) is drawn apart, with the open ends it left; the whole cave keeps its size and place whichever is lit.
 */
export function drawCave(s: CaveSummary, trip: number | null, w: number, h: number): Lines | null {
  const all = s.trips.flatMap((t) => t.lines ?? []);
  if (!all.length) return null;
  const span = (i: number) => {
    let low = Infinity, high = -Infinity;
    for (const l of all) {
      low = Math.min(low, l[i], l[i + 3]);
      high = Math.max(high, l[i], l[i + 3]);
    }
    return [low, high] as const;
  };
  const x = span(0), y = span(1), z = span(2);
  const wide = x[1] - x[0], tall = y[1] - y[0];
  const side = z[1] - z[0] > Math.max(wide, tall);
  const a = side && tall > wide ? 1 : 0, b = side ? 2 : 1;
  const [a0, a1] = [x, y][a], [b0, b1] = side ? z : y;
  const k = Math.max((a1 - a0) / w, (b1 - b0) / h, 0.1) * 1.12;
  const path = (lines: number[][]) => lines.map((l) => `M${l[a]} ${-l[b]}L${l[a + 3]} ${-l[b + 3]}`).join('');
  return {
    box: `${(a0 + a1 - w * k) / 2} ${(-b0 - b1 - h * k) / 2} ${w * k} ${h * k}`,
    k,
    above: !side,
    rest: path(trip === null ? all : s.trips.flatMap((t, i) => (i === trip ? [] : (t.lines ?? [])))),
    lit: trip === null ? '' : path(s.trips[trip]?.lines ?? []),
    ends: trip === null ? [] : s.ends.filter((e) => e.at && s.trips[trip]?.ends.includes(e.station)).map((e) => [e.at![a], -e.at![b]]),
  };
}
