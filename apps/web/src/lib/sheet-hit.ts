// Picking on a sheet (Map Style redirect R4): which drawn line, symbol or word of the map is under a point of the paper
// in the Sheet panel, and the accent highlight drawn over the picked ones. It goes through the very transforms the sheet
// is drawn with (`sheet-geom.ts`), so a click lands on what is drawn. Engine-free: tests/sheethit.check.ts.

import type { PlacedFrame, ProfileSketch3d, SheetPlan } from './engine';
import { frameTransform, mapTransform } from './sheet-geom.ts';
import { frameKind } from './sheet-layout.ts';
import { linesAt } from './line-editor.ts';
import { drawStampHalo, isStampKind, leaderLook, placement } from './symbols.ts';
import { isFillKind } from './fills.ts';
import { smooth, type Pt } from './spline.ts';
import { frameShows } from './frame-layers.ts';

/** A drawn line as the sheet has it (map metres; any third coordinate is ignored). */
export type SheetLine = Pick<ProfileSketch3d, 'id' | 'kind' | 'closed' | 'text' | 'style' | 'straight'> & { points: number[][]; layer?: string };

/** The layer id of a thing of kind `kind` (`layer`: its own layer, when it has one): ink.ts's `layerOf`. */
export type LayerOf = (kind: string, layer?: string) => string | undefined;

/** One window of the map on the paper: a stored sheet's viewframe, or the quick sheet's map box. */
export interface SheetWindow {
  /** Map metres to paper inches (from the lower left). */
  to: (x: number, y: number) => [number, number];
  /** Its outline on the paper, inches. */
  clip: [number, number][];
  /** True when the window shows this drawn thing: its VP Show and trip overrides let it through. */
  shows: (l: SheetLine) => boolean;
  /** A section cell, profile or inset: it does not show the map at its place, so nothing of the map is picked in it. */
  section: boolean;
}

/** How near, in screen pixels, a click must be to a line to pick it (as on the Map). */
export const SHEET_REACH_PX = 7;

const rectOutline = (r: [number, number, number, number]): [number, number][] => [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]];

/** A stored sheet's viewframes as windows, in drawing order (the last is on top); `layerOf` finds each thing's layer for
 *  the frame's VP Show. */
export function storedWindows(frames: PlacedFrame[], layerOf: LayerOf = () => undefined): SheetWindow[] {
  return frames.map((f) => {
    const vis = frameShows(f);
    return { to: frameTransform(f), clip: f.clip.length >= 3 ? f.clip : rectOutline(f.rect), shows: (l: SheetLine) => vis(layerOf(l.kind, l.layer), l.id), section: frameKind(f.shows) !== 'plan' }; // a section cell, a profile or an inset: nothing of the map is picked there (L8)
  });
}

/** The quick sheet's one window: the map box, the cave in its middle. */
export function quickWindows(plan: SheetPlan, bounds: [number, number, number, number, number, number] | null): SheetWindow[] {
  return [{ to: mapTransform(plan, bounds), clip: rectOutline(plan.map), shows: () => true, section: false }];
}

/** True when `p` is inside the polygon (even-odd). */
export function insidePolygon(poly: [number, number][], p: [number, number]): boolean {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i];
    const [xj, yj] = poly[j];
    if (yi > p[1] !== yj > p[1] && p[0] < ((xj - xi) * (p[1] - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

/** The window seen at paper point `p` (the topmost one holding it), or null on bare paper. */
export function windowAt(windows: SheetWindow[], p: [number, number]): SheetWindow | null {
  for (let i = windows.length - 1; i >= 0; i--) if (insidePolygon(windows[i].clip, p)) return windows[i];
  return null;
}

/** Map metres to screen pixels on the paper (y down) through a window: `px` pixels per inch, paper `h` inches high. */
const screenOf = (w: SheetWindow, h: number, px: number) => (q: number[]): Pt => {
  const [x, y] = w.to(q[0], q[1]);
  return [x * px, (h - y) * px];
};

/**
 * The ids of the drawn things under paper point `p` (inches from the lower left), topmost first: lines, symbols and words
 * within reach, then the areas it is inside. Only what the window seen there shows counts; a section cell and bare paper
 * give none. `hidden` is the Show menu's test (a kind switched off is not drawn, so it is not picked).
 */
export function sheetHits(windows: SheetWindow[], h: number, lines: SheetLine[], p: [number, number], px: number, hidden: (kind: string) => boolean = () => false, reachPx = SHEET_REACH_PX): string[] {
  const w = windowAt(windows, p);
  if (!w || w.section) return [];
  const shown = lines.filter((l) => w.shows(l) && !hidden(l.kind)).map((l) => ({ ...l, points: l.points.map((q) => [q[0], q[1]] as Pt) }));
  const to = screenOf(w, h, px);
  return linesAt(shown, to, p[0] * px, (h - p[1]) * px, reachPx, px / 25.4).map((i) => shown[i].id);
}

/**
 * Draws the picked things over the drawn sheet in `color` (the app's accent): a line traced thick, an area tinted, a
 * symbol ringed, words boxed. Each window draws only inside itself and not under windows laid over it.
 */
export function drawSheetPicks(g: CanvasRenderingContext2D, windows: SheetWindow[], h: number, lines: SheetLine[], ids: ReadonlySet<string>, px: number, color: string, hidden: (kind: string) => boolean = () => false): void {
  const picked = lines.filter((l) => ids.has(l.id) && !hidden(l.kind));
  if (!picked.length) return;
  const P = (q: [number, number]): [number, number] => [q[0] * px, (h - q[1]) * px];
  windows.forEach((w, i) => {
    if (w.section) return;
    const mine = picked.filter((l) => w.shows(l));
    if (!mine.length) return;
    g.save();
    g.beginPath();
    for (const c of [w.clip, ...windows.slice(i + 1).map((o) => o.clip)]) {
      c.forEach((q, k) => (k === 0 ? g.moveTo(...P(q)) : g.lineTo(...P(q))));
      g.closePath();
    }
    g.clip('evenodd'); // inside this window, outside the ones over it
    const to = screenOf(w, h, px);
    g.strokeStyle = color;
    g.fillStyle = color;
    g.lineCap = 'round';
    g.lineJoin = 'round';
    g.setLineDash([]);
    for (const l of mine) {
      const pts = l.points.map(to);
      if (isStampKind(l.kind) && pts.length >= 2) {
        if (l.kind === 'callout' || l.kind === 'text') drawStampHalo(g, l.kind, pts[0], pts[1], l.text ?? '', leaderLook(l.style, px / 25.4), pts.slice(2), color);
        else {
          const pl = placement(pts[0], pts[1]);
          g.globalAlpha = 0.9;
          g.lineWidth = 3;
          g.beginPath();
          g.arc(pl.cx, pl.cy, Math.max(pl.r, 6) + 4, 0, Math.PI * 2);
          g.stroke();
        }
        continue;
      }
      const c = smooth(pts, null, 10, !!l.closed, l.straight ?? '').pts;
      if (c.length < 2) continue;
      if (isFillKind(l.kind) && c.length >= 3) {
        g.globalAlpha = 0.16;
        g.beginPath();
        c.forEach((q, k) => (k === 0 ? g.moveTo(q[0], q[1]) : g.lineTo(q[0], q[1])));
        g.closePath();
        g.fill();
      }
      g.globalAlpha = 0.55;
      g.lineWidth = 6;
      g.beginPath();
      c.forEach((q, k) => (k === 0 ? g.moveTo(q[0], q[1]) : g.lineTo(q[0], q[1])));
      if (l.closed) g.closePath();
      g.stroke();
    }
    g.restore();
  });
}
