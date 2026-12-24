// Page layout on sheets (spec docs/superpowers/specs/2026-12-23-sheet-layout-design.md): where the legend's entries
// sit in its box, which colour a styled word takes, what each viewframe shows, and the main frame's extent outlined on
// an inset. Engine-free (types only), so tests/sheetlayout.check.ts runs it on its own.

import type { PlacedFrame } from './engine';
import { frameTransform } from './sheet-geom.ts';

/** The room above the legend's rows for its caption, inches (`LEGEND_HEAD` in cave-sheet). */
export const LEGEND_HEAD = 0.3;
/** The room below the legend's last row, inches (as cave-sheet sizes the box). */
export const LEGEND_FOOT = 0.08;
/** The most entries a legend lists. */
export const LEGEND_MAX = 12;

/** One entry's place in the legend: the left of its column, the middle of its row (inches from the paper's lower left)
 *  and the column's width. */
export interface LegendSlot {
  x: number;
  y: number;
  w: number;
}

/**
 * Where `n` entries go in a legend box `[x1, y1, x2, y2]` (inches, y up): below the caption, `cols` columns of `rows` rows,
 * filled a row at a time (first entry top left, second top right), at most `cols * rows` and at most 12 of them.
 */
export function legendSlots(rect: [number, number, number, number], cols: number, rows: number, n: number): LegendSlot[] {
  const c = Math.max(1, Math.floor(cols));
  const r = Math.max(1, Math.floor(rows));
  const count = Math.max(0, Math.min(n, c * r, LEGEND_MAX));
  const w = (rect[2] - rect[0]) / c;
  const rowH = Math.max(0, rect[3] - rect[1] - LEGEND_HEAD - LEGEND_FOOT) / r;
  const top = rect[3] - LEGEND_HEAD;
  const out: LegendSlot[] = [];
  for (let i = 0; i < count; i++) {
    const col = i % c;
    const row = Math.floor(i / c);
    out.push({ x: rect[0] + col * w, y: top - (row + 0.5) * rowH, w });
  }
  return out;
}

/** The colour of a `styled` word: the paper's colour (on a banner's dark strip) or the ink; in black and white the paper
 *  is white and the ink black whatever the Map Style says. */
export function styledColour(paper: boolean, colour: boolean, back: string, ink: string): string {
  if (!colour) return paper ? '#ffffff' : '#000000';
  return paper ? back : ink;
}

/** The paper's margin, inches (cave-sheet's `MARGIN_INCHES`): the texture covers the margin box inside it. */
export const SHEET_MARGIN_IN = 0.5;

/** The margin box of a `w` x `h` inch sheet in canvas pixels `[x, y, w, h]` at `px` per inch. */
export function marginBoxPx(w: number, h: number, px: number): [number, number, number, number] {
  const m = Math.min(SHEET_MARGIN_IN, w / 4, h / 4);
  return [m * px, m * px, (w - 2 * m) * px, (h - 2 * m) * px];
}

/** What a viewframe shows: the map (`''`), a station's cross section, a run's extended profile or the whole cave
 *  small; `other` for a kind a newer version wrote, which draws nothing here (as cave-sheet's `is_plan` is false). */
export type FrameKind = 'plan' | 'section' | 'profile' | 'inset' | 'other';
export function frameKind(shows: string): FrameKind {
  if (shows === '') return 'plan';
  if (shows.startsWith('section:')) return 'section';
  if (shows.startsWith('profile:')) return 'profile';
  if (shows === 'inset') return 'inset';
  return 'other';
}

/** The run a profile frame shows ('' for the longest run). */
export function profileRun(shows: string): string {
  return shows.startsWith('profile:') ? shows.slice('profile:'.length) : '';
}

/** The sheet's main frame: its first plan frame, else its first frame (as cave-sheet's `main_frame`). */
export function mainFrame<F extends { shows: string }>(frames: F[]): F | null {
  return frames.find((f) => frameKind(f.shows) === 'plan') ?? frames[0] ?? null;
}

/** Where a paper point (inches) lands on the map (metres) through a viewframe: `frameTransform` run backwards. */
export function paperToFrameMap(f: PlacedFrame, p: [number, number]): [number, number] {
  const mx = (f.rect[0] + f.rect[2]) / 2;
  const my = (f.rect[1] + f.rect[3]) / 2;
  const t = (f.twist * Math.PI) / 180;
  const c = Math.cos(t);
  const s = Math.sin(t);
  const k = f.k || 1e-9;
  const dx = (p[0] - mx) / k;
  const dy = (p[1] - my) / k;
  return [f.center[0] + c * dx + s * dy, f.center[1] - s * dx + c * dy];
}

/**
 * The main frame's extent as an inset frame shows it: the main frame's four corners (lower left, lower right, upper
 * right, upper left) taken to the map and brought onto the paper through the inset, inches.
 */
export function insetOutline(main: PlacedFrame, inset: PlacedFrame): [number, number][] {
  const [x0, y0, x1, y1] = main.rect;
  const to = frameTransform(inset);
  return ([[x0, y0], [x1, y0], [x1, y1], [x0, y1]] as [number, number][]).map((p) => {
    const m = paperToFrameMap(main, p);
    return to(m[0], m[1]);
  });
}
