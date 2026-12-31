// Drawing sketches in Trim & Place's small view: from a picture shrunk once, through a grid coarse enough to keep up
// with a point being dragged and fine when it is let go.
import type { SketchSpot } from './engine';
import { drawWarped, warpAt, warpGrid } from './scan-warp';
import { boxOf } from './place-words';

/** The longest side of the shrunk picture: plenty for a view a few hundred pixels across. */
const SMALL = 1400;
const kept = new WeakMap<HTMLImageElement, { img: HTMLCanvasElement; k: number }>();

/** The page's picture shrunk for drawing (made once), and what a scan pixel is times to be one of its own. */
export function small(img: HTMLImageElement): { img: CanvasImageSource; k: number } {
  const k = SMALL / Math.max(img.naturalWidth, img.naturalHeight);
  if (k >= 1) return { img, k: 1 };
  let s = kept.get(img);
  if (!s) {
    const c = document.createElement('canvas');
    c.width = Math.round(img.naturalWidth * k);
    c.height = Math.round(img.naturalHeight * k);
    c.getContext('2d')!.drawImage(img, 0, 0, c.width, c.height);
    s = { img: c, k };
    kept.set(img, s);
  }
  return s;
}

type To = (x: number, y: number) => [number, number];

/** Where a scan pixel is in the view the sketch is placed in (metres). */
export function spotAt(spot: SketchSpot, x: number, y: number): [number, number] {
  if (spot.bend) return warpAt(spot.bend, x, y);
  const m = spot.matrix;
  return [m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5]];
}

/** The outline with points enough along it to follow a bend. */
export function dense(outline: [number, number][], step: number): [number, number][] {
  return outline.flatMap((p, i) => {
    const q = outline[(i + 1) % outline.length];
    const n = Math.max(1, Math.ceil(Math.hypot(q[0] - p[0], q[1] - p[1]) / step));
    return Array.from({ length: n }, (_, j): [number, number] => [p[0] + ((q[0] - p[0]) * j) / n, p[1] + ((q[1] - p[1]) * j) / n]);
  });
}

/** Draws one sketch where it is placed. `to` takes the view's metres to the screen. */
export function drawSketch(g: CanvasRenderingContext2D, img: HTMLImageElement, outline: [number, number][], spot: SketchSpot, to: To, o: { dragging: boolean; edge: string; dashed: boolean }): void {
  const s = small(img);
  const loop: [number, number][] = outline.length ? outline : [[0, 0], [img.naturalWidth, 0], [img.naturalWidth, img.naturalHeight], [0, img.naturalHeight]];
  const [x0, y0, x1, y1] = boxOf(loop);
  const step = Math.max(8, Math.max(x1 - x0, y1 - y0) / (o.dragging ? 16 : 40));
  const edge = (spot.bend ? dense(loop, step) : loop).map((p) => to(...spotAt(spot, p[0], p[1])));
  const path = () => {
    g.beginPath();
    edge.forEach((p, i) => (i ? g.lineTo(p[0], p[1]) : g.moveTo(p[0], p[1])));
    g.closePath();
  };
  g.save();
  path();
  g.clip();
  if (spot.bend) {
    const grid = warpGrid(spot.bend, { x0, y0, w: x1 - x0, h: y1 - y0 }, o.dragging ? 8 : 20);
    drawWarped(g, s.img, { ...grid, src: grid.src.map((p) => [p[0] * s.k, p[1] * s.k]) }, to);
  } else {
    const [a, b, c] = [to(...spotAt(spot, 0, 0)), to(...spotAt(spot, 1 / s.k, 0)), to(...spotAt(spot, 0, 1 / s.k))];
    g.transform(b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1], a[0], a[1]);
    g.drawImage(s.img, 0, 0);
  }
  g.restore();
  g.save();
  path();
  g.strokeStyle = o.edge;
  g.lineWidth = 1.5;
  if (o.dashed) g.setLineDash([5, 4]);
  g.stroke();
  g.restore();
}
