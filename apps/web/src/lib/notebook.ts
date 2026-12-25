// The Survey Notebook's pure parts: what the engine sends for a page, and how a cell's text is read
// and shown. Lengths go through `units.ts` (the View tab's unit decides what people read and type);
// compass and clino cells are degrees and never change with the unit.

import { lengthText, parseLength, type Units } from './units.ts';

export interface Lrud {
  left: number | null;
  right: number | null;
  up: number | null;
  down: number | null;
  left_open: boolean;
  right_open: boolean;
  up_open: boolean;
  down_open: boolean;
  /** The near reading of a side read twice (`2.5/10`: a ledge at 2.5, the full extent at 10); the side holds the far one. */
  left_near?: number | null;
  right_near?: number | null;
  up_near?: number | null;
  down_near?: number | null;
}
export type RowKind = 'station' | 'shot' | 'splay' | 'gap';
export interface NotebookRow {
  kind: RowKind;
  label: string;
  station: string | null;
  shot: string | null;
  anchor: boolean;
  lrud: Lrud | null;
  lrud_editable: boolean;
  note: string;
  note_source: string | null;
  distance: number | null;
  az_fs: number | null;
  az_bs: number | null;
  inc_fs: number | null;
  inc_bs: number | null;
  total: number | null;
  excluded: boolean;
  warn: string;
}
export interface NotebookClosure {
  kind: 'loop' | 'tie';
  shot: string;
  row: number;
  path: string[];
  horizontal: number;
  vertical: number;
  length: number;
  percent: number | null;
}
export interface NotebookPage {
  trip: string;
  index: number;
  name: string;
  date: string;
  team: string;
  instruments: string;
  unit: 'ft' | 'm';
  declination: number | null;
  /** The trip's station prefix (`B`: new stations are B1, B2, ...), or ''. */
  prefix: string;
  /** The station the trip starts from (id), or null. */
  start: string | null;
  /** That station's label, or ''. */
  start_label: string;
  rows: NotebookRow[];
  totals: { length: number; shots: number; splays: number; stations: number; warnings: number };
  closures: NotebookClosure[];
}
export interface TripChoice {
  id: string;
  index: number;
  name: string;
  date: string;
  shots: number;
}

/** One trip's settings and totals (crates/cave-notebook `TripDetail`): what a picked trip's settings read. */
export interface TripDetail {
  id: string;
  index: number;
  count: number;
  name: string;
  date: string;
  instruments: string;
  declination: number | null;
  /** `file`, `user` (typed), `igrf`, or ''. */
  declination_source: string;
  unit: 'ft' | 'm';
  tape_mode: 'slope' | 'horizontal';
  prefix: string;
  start: string | null;
  start_label: string;
  shots: number;
  splays: number;
  /** Metres. */
  length: number;
  /** Shots with a bearing: what a declination change turns. */
  bearings: number;
}

export type Side = 'left' | 'right' | 'up' | 'down';
export const SIDES: Side[] = ['left', 'right', 'up', 'down'];
export const SIDE_LETTER: Record<Side, string> = { left: 'L', right: 'R', up: 'U', down: 'D' };

/** A passage dimension as the cell shows it: the number in the display unit, `2.5/10` for a ledge and the full extent
 * past it, `P` for open passage, `2.5/P` for a ledge with open passage past it. */
export function lrudText(value: number | null, open: boolean, u: Units, near: number | null = null): string {
  const parts = [near, value].filter((v) => v !== null).map((v) => lengthText(v, u));
  if (value === null) return open ? 'P' : '';
  return [...parts, ...(open ? ['P'] : [])].join('/');
}

/**
 * Reads a passage-dimension cell. Blank is not measured, `P` is open passage (looked, no wall),
 * `2.5/10` is a ledge and the full extent past it (either order; the larger is the extent, and two the same are one),
 * `2.5/P` a ledge with open passage past it (kept as the length and open, as the old suite wrote it),
 * anything else is a length in the display unit. `undefined` means it is not understood.
 */
export function parseLrud(text: string, u: Units): { value: number | null; open: boolean; near?: number } | undefined {
  const t = text.trim();
  if (t === '') return { value: null, open: false };
  if (/^p$/i.test(t)) return { value: null, open: true };
  if (t.includes('/')) {
    const all = t.split('/').map((p) => p.trim());
    const parts = all.filter((p) => !/^p$/i.test(p));
    const open = parts.length < all.length;
    if (open && all.length - parts.length === 1 && parts.length) {
      const rest = parseLrud(parts.join('/'), u);
      return rest && rest.value !== null ? { ...rest, open } : undefined;
    }
    if (open || parts.length !== 2) return undefined;
    // `2.5/10 ft`: a unit written once, at the end, is both numbers'
    const unit = /^[\d.]+\s*([a-z]+|'|")$/i.exec(parts[1])?.[1];
    if (unit && /^[\d.]+$/.test(parts[0])) parts[0] += unit;
    const [a, b] = parts.map((p) => parseLength(p, u));
    if (a === null || b === null || a < 0 || b < 0) return undefined;
    return a === b ? { value: a, open: false } : { value: Math.max(a, b), open: false, near: Math.min(a, b) };
  }
  const m = parseLength(t, u);
  return m === null || m < 0 ? undefined : { value: m, open: false };
}

/** A compass or clino reading as the cell shows it (one decimal, no trailing zero). */
export function angleText(v: number | null): string {
  return v === null ? '' : `${+v.toFixed(1)}`;
}

/** Reads a compass (0 to 360) or clino (-90 to 90) cell. `null` is blank, `undefined` not understood. */
export function parseAngle(text: string, kind: 'compass' | 'clino'): number | null | undefined {
  const t = text.trim();
  if (t === '' || t === '--') return null;
  if (!/^[+-]?\d+(\.\d+)?$/.test(t)) return undefined;
  const v = parseFloat(t);
  if (kind === 'clino') return v >= -90 && v <= 90 ? v : undefined;
  return v >= 0 && v <= 360 ? v % 360 : undefined;
}

/** A station's dimensions with one side replaced, its near reading with it (none unless given). */
export function withSide(l: Lrud | null, side: Side, value: number | null, open: boolean, near: number | null = null): Lrud {
  const base: Lrud = l ?? { left: null, right: null, up: null, down: null, left_open: false, right_open: false, up_open: false, down_open: false };
  return { ...base, [side]: value, [`${side}_open`]: open, [`${side}_near`]: near };
}

/**
 * The station a surveyor writes next: the same name with its trailing number one higher (`A93` is
 * followed by `A94`, `B2a` by... nothing, a name that does not end in a number has no obvious next).
 * Skips names already taken, so a suggestion never silently joins an existing station and closes
 * a loop. Empty when there is no suggestion. With the trip's station `prefix` (crates/cave-notebook
 * `suggest_next_prefixed`), standing anywhere but one of the prefix's stations gives the first free
 * `<prefix><n>`: two teams surveying from one tie-in never hand out the same names.
 */
export function suggestNext(from: string, taken: ReadonlySet<string>, prefix = ''): string {
  const p = prefix.trim();
  if (p) {
    const f = from.trim();
    if (!(f.startsWith(p) && /^\d+$/.test(f.slice(p.length)))) {
      for (let n = 1; n <= 1000; n++) if (!taken.has(`${p}${n}`)) return `${p}${n}`;
      return '';
    }
  }
  const m = /^(.*?)(\d+)$/.exec(from.trim());
  if (!m) return '';
  const width = m[2].length;
  let n = parseInt(m[2], 10);
  for (let i = 0; i < 1000; i++) {
    n += 1;
    const next = `${m[1]}${String(n).padStart(m[2].startsWith('0') ? width : 0, '0')}`;
    if (!taken.has(next)) return next;
  }
  return '';
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/** A trip's date as people read it (`2024-05-11` → `11 May 2024`); anything else is shown as written, blank as "No date". */
export function tripDateText(date: string): string {
  const d = date.trim();
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(d);
  if (!m) return d || 'No date';
  const month = MONTHS[parseInt(m[2], 10) - 1];
  return month ? `${parseInt(m[3], 10)} ${month} ${m[1]}` : d;
}

/** The desktop Notebook bar's one-line summary of a trip: `11 May 2024 · Decl. — · 3 cavers · DistoX2`. */
export function tripSummary(t: { date: string; declination: number | null; cavers: number; instruments: string }): string {
  const decl = t.declination === null ? 'Decl. —' : `Decl. ${Math.round(t.declination * 10) / 10}°`;
  const team = t.cavers === 0 ? 'No team' : t.cavers === 1 ? '1 caver' : `${t.cavers} cavers`;
  return [tripDateText(t.date), decl, team, t.instruments.trim() || 'No instruments'].join(' · ');
}

/** How far a shot row swiped left must go (px) before it opens to show Delete, or swiped back before it closes. */
export const SWIPE_OPEN = 60;
/** How wide the Delete behind a shot row is (px). */
export const SWIPE_WIDTH = 88;

/** Where a shot row sits while being dragged `dx` px (negative is left), from open or closed: never past Delete, never right of home. */
export function swipeOffset(dx: number, open: boolean, width = SWIPE_WIDTH): number {
  return Math.max(-width, Math.min(0, dx + (open ? -width : 0)));
}

/** Whether a shot row is open once the finger lifts after moving `dx` px: 60 px left opens it, 60 px right closes it. */
export function swipeEnd(dx: number, open: boolean, threshold = SWIPE_OPEN): boolean {
  return open ? dx < threshold : dx <= -threshold;
}
