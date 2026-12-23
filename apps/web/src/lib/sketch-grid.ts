// What is new for a drawing at a paper scale: the grid, and turning "inches of paper to feet of ground" into
// screen pixels. Everything else comes from what the app already has: the list of scales is the Sheet
// panel's (`engine.sheetOptions().scales`), lengths and feet are `units.ts`. Pure and tested
// (tests/sketchgrid.check.ts).
//
// The grid is the same at every scale and every zoom: a chosen size of square (1 ft, 2 ft, 5 ft, 10 ft) with a
// heavy line every 10 ft whatever the square, fixed in the world (it moves with the drawing). It opens at 2 ft squares. It is
// never re-spaced to suit the zoom; when it would be too fine to see, the fine lines are left out.

import { FOOT, formatLength } from './units.ts';

/** Pixels in a paper inch. The CSS inch: it is what a browser prints at, and the best a web page can know of a screen. */
export const PX_PER_INCH = 96;

/** The scale a drawing opens at: 1 inch of paper to 20 feet of ground. */
export const DEFAULT_FEET_PER_INCH = 20;

/** Pixels per metre of ground at `feetPerInch` feet to the paper inch. */
export const pxPerMetre = (feetPerInch: number): number => PX_PER_INCH / (feetPerInch * FOOT);

/** The feet to the paper inch a pixels-per-metre figure is. */
export const feetPerInch = (pxPerM: number): number => PX_PER_INCH / (pxPerM * FOOT);

/** A grid: the square (`minorM`) and the heavy line (`majorM`), in metres. */
export interface GridSpec {
  minorM: number;
  majorM: number;
}

/** The heavy line is always every 10 ft, whatever the square. */
export const MAJOR_FT = 10;

/** The grids on offer: `key` is the square in feet; the heavy line is every 10 ft (a 10 ft square is all heavy). */
export const GRIDS = [1, 2, 5, 10].map((ft) => ({ key: String(ft), label: `${ft} ft squares`, minorM: ft * FOOT, majorM: MAJOR_FT * FOOT }));

/** The grid: 2 ft squares, a heavy line every 10 ft (5 squares), in metres. The one a drawing opens with. */
export const GRID: GridSpec = { minorM: 2 * FOOT, majorM: MAJOR_FT * FOOT };

/** How strong the heavy lines are by default (0 to 1); the fine lines are a third of it. */
export const GRID_OPACITY_DEFAULT = 0.3;
/** The strength of the heavy and the fine lines for a stored opacity (anything unusable is the default). */
export function gridAlphas(opacity: unknown): { heavy: number; minor: number } {
  const o = typeof opacity === 'number' && Number.isFinite(opacity) ? Math.min(1, Math.max(0.02, opacity)) : GRID_OPACITY_DEFAULT;
  return { heavy: o, minor: o * 0.35 };
}

/** The stored choice that shows no grid. */
export const GRID_OFF = 'off';

/** The grid a stored choice shows in a view: `null` for "off", the default grid for anything unrecognised. */
export const gridChoice = (key: unknown): GridSpec | null => (key === GRID_OFF ? null : gridFor(key));

/** The grid a stored choice names (a key of `GRIDS`), or the default for anything else. */
export const gridFor = (key: unknown): GridSpec => GRIDS.find((g) => g.key === String(key)) ?? GRID;

/** Fewest pixels between lines for them to be worth drawing: closer than this they only make a haze. */
export const MIN_GRID_PX = 4;

/** Which of the grid's lines are far enough apart to draw at this zoom (the spacing itself never changes). */
export function visibleGrid(pxPerM: number, grid: GridSpec = GRID): { minor: boolean; major: boolean } {
  return { minor: grid.minorM * pxPerM >= MIN_GRID_PX, major: grid.majorM * pxPerM >= MIN_GRID_PX };
}

/** The scale (one of `scales`, the Sheet panel's Scale list) a pixels-per-metre figure is, within half a percent; `null` for one zoomed to. */
export function matchScale<S extends { feet_per_inch: number }>(pxPerM: number, scales: readonly S[]): S | null {
  return scales.find((s) => Math.abs(pxPerMetre(s.feet_per_inch) - pxPerM) / pxPerM < 0.005) ?? null;
}

/** What to call a scale: the list's own label, or `1" = 17 ft` for one zoomed to. */
export function describeScale(pxPerM: number, scales: readonly { label: string; feet_per_inch: number }[]): string {
  const known = matchScale(pxPerM, scales);
  if (known) return known.label;
  const f = feetPerInch(pxPerM);
  return `1" = ${f >= 10 ? Math.round(f) : +f.toFixed(1)} ft`;
}

/** Grid line positions (metres) covering [from, to] at `step`, each tagged heavy when it falls on a multiple of `major`. */
export function gridLines(from: number, to: number, step: number, major: number, maxLines = 400): { at: number; heavy: boolean }[] {
  if (!(step > 0) || !(to > from)) return [];
  const first = Math.ceil(from / step - 1e-9);
  const last = Math.floor(to / step + 1e-9);
  if (last - first > maxLines) return [];
  const out: { at: number; heavy: boolean }[] = [];
  for (let i = first; i <= last; i++) {
    const at = i * step;
    const k = at / major;
    out.push({ at, heavy: Math.abs(k - Math.round(k)) < 1e-6 });
  }
  return out;
}

/** The grid's size as it is captioned: "2 ft / 10 ft". */
export const gridCaption = (grid: GridSpec = GRID): string => `${formatLength(grid.minorM, 'imperial')} / ${formatLength(grid.majorM, 'imperial')}`;

/** Thin dark lines on a light page read much weaker than light lines on a dark one: the grid is lifted by this there. */
export const LIGHT_PAGE_LIFT = 1.8;

/** True for a dark ink colour (`#rgb`, `#rrggbb` or `rgb(...)`), which means a light page under it. */
export function darkInk(css: string): boolean {
  const c = css.trim();
  let rgb: number[] | null = null;
  const h3 = /^#([0-9a-f]{3})$/i.exec(c);
  const h6 = /^#([0-9a-f]{6})/i.exec(c);
  const fn = /rgba?\(\s*(\d+)[\s,]+(\d+)[\s,]+(\d+)/i.exec(c);
  if (h3) rgb = [0, 1, 2].map((i) => parseInt(h3[1][i] + h3[1][i], 16));
  else if (h6) rgb = [0, 2, 4].map((i) => parseInt(h6[1].slice(i, i + 2), 16));
  else if (fn) rgb = [+fn[1], +fn[2], +fn[3]];
  if (!rgb) return false;
  return (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]) / 255 < 0.5;
}

/**
 * Draws the grid over a pane. `toWorld` and the pane size give the visible area; `tx` and `ty` place the
 * origin. Fine lines are left out when closer than `MIN_GRID_PX`; the spacing never changes.
 */
export function drawGrid(g: CanvasRenderingContext2D, t: { scale: number; tx: number; ty: number }, w: number, h: number, ink: string, grid: GridSpec = GRID, opacity: number = GRID_OPACITY_DEFAULT, origin: readonly [number, number] = [0, 0]): void {
  const alpha = gridAlphas(opacity);
  const shown = visibleGrid(t.scale, grid);
  if (!shown.major) return;
  // the grid's 0,0 is `origin` (the entrance): lines are worked out relative to it, then put back
  const x0 = (0 - t.tx) / t.scale - origin[0];
  const x1 = (w - t.tx) / t.scale - origin[0];
  const y1 = t.ty / t.scale - origin[1];
  const y0 = (t.ty - h) / t.scale - origin[1];
  const step = shown.minor ? grid.minorM : grid.majorM;
  g.save();
  g.lineWidth = 1;
  g.strokeStyle = ink;
  const lift = darkInk(ink) ? LIGHT_PAGE_LIFT : 1;
  for (const heavy of [false, true]) {
    g.globalAlpha = Math.min(1, (heavy ? alpha.heavy : alpha.minor) * lift);
    g.beginPath();
    for (const l of gridLines(x0, x1, step, grid.majorM)) {
      if (l.heavy !== heavy) continue;
      const x = Math.round(t.tx + (origin[0] + l.at) * t.scale) + 0.5;
      g.moveTo(x, 0);
      g.lineTo(x, h);
    }
    for (const l of gridLines(y0, y1, step, grid.majorM)) {
      if (l.heavy !== heavy) continue;
      const y = Math.round(t.ty - (origin[1] + l.at) * t.scale) + 0.5;
      g.moveTo(0, y);
      g.lineTo(w, y);
    }
    g.stroke();
  }
  g.restore();
}
