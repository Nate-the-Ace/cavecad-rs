// Drawing a placed scan in a 2D view (Profile, Cross Section): the picture is carried by the fit's
// matrix into the view's metres and from there to the screen, clipped to its outline when it has one.
// Drawn before the lines, so the survey is always on top of it.

import type { ScanPlacement } from './engine';
import { drawWarped, warpAt, warpGrid } from './scan-warp';

/** The screen's frame: where the view's origin sits and how many pixels one metre is (y goes up). */
export interface Frame {
  ox: number;
  oy: number;
  scale: number;
}

/** The six numbers taking a scan pixel to the screen, for `ctx.transform`. */
export function screenMatrix(m: ScanPlacement['matrix'], f: Frame): [number, number, number, number, number, number] {
  return [f.scale * m[0], -f.scale * m[3], f.scale * m[1], -f.scale * m[4], f.ox + f.scale * m[2], f.oy - f.scale * m[5]];
}

/** Keeps what is drawn next to a stretch along a profile (`clip`, metres); nothing to do without one. */
export function clipAlong(g: CanvasRenderingContext2D, clip: ScanPlacement['clip'], f: Frame) {
  if (!clip) return;
  const FAR = 1e5;
  const x0 = clip[0] === null ? -FAR : f.ox + f.scale * clip[0];
  const x1 = clip[1] === null ? FAR : f.ox + f.scale * clip[1];
  g.beginPath();
  g.rect(x0, -FAR, x1 - x0, 2 * FAR);
  g.clip();
}

/** Whether a place this far along a profile is on the stretch a scan shows. */
export const onStretch = (clip: ScanPlacement['clip'], s: number): boolean => !clip || ((clip[0] === null || s >= clip[0]) && (clip[1] === null || s <= clip[1]));

/** Draws one placed scan at `opacity`, clipped to its trim. */
export function drawScan(g: CanvasRenderingContext2D, img: CanvasImageSource, p: Pick<ScanPlacement, 'matrix' | 'trim' | 'warp' | 'clip'>, f: Frame, opacity: number) {
  g.save();
  clipAlong(g, p.clip, f);
  g.globalAlpha = opacity;
  if (p.warp) {
    // A rubber sheet: the picture is drawn through a grid that follows the warp, clipped to the warped outline.
    const w = p.warp;
    const to = (x: number, y: number): [number, number] => [f.ox + f.scale * x, f.oy - f.scale * y];
    const size = img as { width?: number; height?: number; naturalWidth?: number; naturalHeight?: number };
    const iw = size.naturalWidth ?? size.width ?? 1;
    const ih = size.naturalHeight ?? size.height ?? 1;
    if (p.trim && p.trim.length >= 3) {
      g.beginPath();
      p.trim.forEach((q, i) => {
        const s = to(...warpAt(w, q[0], q[1]));
        if (i) g.lineTo(s[0], s[1]);
        else g.moveTo(s[0], s[1]);
      });
      g.closePath();
      g.clip();
    }
    drawWarped(g, img, warpGrid(w, { x0: 0, y0: 0, w: iw, h: ih }), to);
    g.restore();
    return;
  }
  g.transform(...screenMatrix(p.matrix, f));
  if (p.trim && p.trim.length >= 3) {
    g.beginPath();
    p.trim.forEach((q, i) => (i ? g.lineTo(q[0], q[1]) : g.moveTo(q[0], q[1])));
    g.closePath();
    g.clip();
  }
  g.drawImage(img, 0, 0);
  g.restore();
}

/** A scan pixel in the view's metres, through the warp when it has one, else the matrix. */
export function scanToView(p: Pick<ScanPlacement, 'matrix' | 'warp'>, px: number, py: number): [number, number] {
  if (p.warp) return warpAt(p.warp, px, py);
  const m = p.matrix;
  return [m[0] * px + m[1] * py + m[2], m[3] * px + m[4] * py + m[5]];
}

/**
 * The outline a placed scan covers, in the view's metres: its trim, or the whole picture (`size`, pixels; null when the
 * picture is not here yet). Edges are split into steps so a warped scan's outline follows the warp.
 */
export function scanOutline(p: Pick<ScanPlacement, 'matrix' | 'warp' | 'trim'>, size: { w: number; h: number } | null): [number, number][] | null {
  const ring: [number, number][] | null = p.trim && p.trim.length >= 3 ? p.trim : size ? [[0, 0], [size.w, 0], [size.w, size.h], [0, size.h]] : null;
  if (!ring) return null;
  const steps = p.warp ? 12 : 1;
  const out: [number, number][] = [];
  for (let i = 0; i < ring.length; i++) {
    const a = ring[i];
    const b = ring[(i + 1) % ring.length];
    for (let k = 0; k < steps; k++) out.push(scanToView(p, a[0] + ((b[0] - a[0]) * k) / steps, a[1] + ((b[1] - a[1]) * k) / steps));
  }
  return out;
}

/** Whether a point is inside a closed outline (even-odd). */
export function insidePolygon(poly: [number, number][], x: number, y: number): boolean {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i];
    const [xj, yj] = poly[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

/** Draws a picked scan's outline over it (view metres to screen through the frame). */
export function drawScanOutline(g: CanvasRenderingContext2D, outline: [number, number][], f: Frame, colour: string) {
  g.save();
  g.strokeStyle = colour;
  g.lineWidth = 2;
  g.setLineDash([6, 4]);
  g.beginPath();
  outline.forEach(([x, y], i) => (i ? g.lineTo(f.ox + f.scale * x, f.oy - f.scale * y) : g.moveTo(f.ox + f.scale * x, f.oy - f.scale * y)));
  g.closePath();
  g.stroke();
  g.restore();
}
