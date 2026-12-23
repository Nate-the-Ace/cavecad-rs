// Picking on a sheet (lib/sheet-hit.ts): a click on the paper finds the drawn line, symbol or word under it through the
// same transforms the sheet is drawn with; bare frame paper finds nothing (so the panel's frame picking goes on as before).
import { quickWindows, sheetHits, storedWindows, windowAt, type SheetLine } from '../src/lib/sheet-hit.ts';
import { frameTransform, mapTransform } from '../src/lib/sheet-geom.ts';
import type { PlacedFrame, SheetPlan } from '../src/lib/engine';

let failed = 0;
const eq = (a: unknown, b: unknown, what: string) => {
  if (JSON.stringify(a) !== JSON.stringify(b)) {
    failed++;
    console.error(`FAIL ${what}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`);
  }
};

const H = 8.5; // paper height, inches
const PX = 100; // pixels per inch
const frame = (id: string, rect: [number, number, number, number], extra: Partial<PlacedFrame> = {}): PlacedFrame => ({ id, rect, clip: [], center: [0, 0], k: 0.1, twist: 0, hidden: [], label: '', shows: '', ...extra });
// a main frame: map (0, 0) at the middle of the box (3, 2.5), 0.1 inch of paper per metre
const main = frame('main', [1, 1, 5, 4]);
const wall: SheetLine = { id: 'w1', kind: 'wall', closed: false, points: [[-10, 0, 0], [10, 0, 0]] };
// a symbol at (15, 10) m, 1 m across (0.1 in = 10 px): lands at (4.5, 3.5) on the paper
const sym: SheetLine = { id: 's1', kind: 'sym-stal', closed: false, points: [[15, 10, 0], [15, 11, 0]] };
const lines = [wall, sym];
const hits = (frames: PlacedFrame[], p: [number, number], hidden?: (k: string) => boolean) => sheetHits(storedWindows(frames), H, lines, p, PX, hidden);

eq(hits([main], [3, 2.5]), ['w1'], 'a point on the line hits it');
eq(hits([main], [3, 2.53]), ['w1'], 'a point 3 px off the line is within reach');
eq(hits([main], [3, 3]), [], 'a point half an inch off the line misses');
eq(hits([main], [4.52, 3.47]), ['s1'], "a point inside the symbol's box hits it");
eq(hits([main], [4.5, 3.8]), [], 'a point well clear of the symbol misses');
eq(hits([main], [0.5, 2.5]), [], 'outside every frame: bare paper, nothing');
// VP Show: a layer the frame hides is not picked there (layers found by kind, as ink.ts's layerOf does)
const layerOf = (kind: string, layer?: string) => layer ?? `L-${kind}`;
const vpHits = (frames: PlacedFrame[], p: [number, number]) => sheetHits(storedWindows(frames, layerOf), H, lines, p, PX);
eq(vpHits([frame('main', [1, 1, 5, 4], { layers: { 'L-wall': { show: false } } })], [3, 2.5]), [], 'a layer the frame hides is not picked');
eq(vpHits([frame('main', [1, 1, 5, 4], { layers: { 'L-wall': { color: '#ff0000' } } })], [3, 2.5]), ['w1'], 'a VP colour alone hides nothing');
eq(vpHits([frame('main', [1, 1, 5, 4], { hide: ['w1'] })], [3, 2.5]), [], "a thing the frame's trip override hides is not picked");
eq(hits([main], [3, 2.5], (k) => k === 'wall'), [], 'a kind the Show menu hides is not picked');
eq(hits([frame('cell', [1, 1, 5, 4], { shows: 'section:A1' })], [3, 2.5]), [], 'a section cell shows no map: nothing picked');
// a detail frame laid over the main one shows its own map: the main frame's line is not under the point there
const detail = frame('detail', [2.5, 2, 3.5, 3], { center: [100, 100], k: 0.5 });
eq(hits([main, detail], [3, 2.5]), [], 'the frame on top decides what is under the point');
eq(windowAt(storedWindows([main, detail]), [3, 2.5])?.clip[0], [2.5, 2], 'the topmost frame holds the point');
// a frame turned 90°: the east-west line runs up the paper
const turned = frame('main', [1, 1, 5, 4], { twist: 90 });
eq(hits([turned], [3, 3.4]), ['w1'], 'a turned frame turns the line with it');
eq(hits([turned], [3.9, 2.5]), [], 'and the unturned place is empty');
// a frame clipped to a polygon picks only inside it
const clipped = frame('main', [1, 1, 5, 4], { clip: [[1, 1], [3.2, 1], [3.2, 4], [1, 4]] });
eq(hits([clipped], [3, 2.5]), ['w1'], 'inside the clip outline');
eq(hits([clipped], [3.5, 2.5]), [], 'outside the clip outline (still in the box)');
// frame Shift-click is unaffected: bare paper inside a frame finds no line, so the panel's frame picking runs as before
eq(hits([main], [1.5, 1.5]), [], 'bare frame paper finds no line');
// the quick sheet: the cave's middle at the middle of the map box, at the plan's scale
const plan: SheetPlan = { w: 11, h: H, map: [0.5, 0.5, 10.5, 8], feet_per_inch: 50, shapes: [], turned: false, fits: true };
const bounds: [number, number, number, number, number, number] = [-20, -5, 0, 20, 5, 0];
const k = 1 / 0.3048 / 50; // inches per metre
const q = (x: number, y: number): [number, number] => [5.5 + x * k, 4.25 + y * k];
eq(sheetHits(quickWindows(plan, bounds), H, lines, q(0, 0), PX), ['w1'], 'the quick sheet: on the line');
eq(sheetHits(quickWindows(plan, bounds), H, lines, q(0, 3), PX), [], 'the quick sheet: off the line');
eq(sheetHits(quickWindows(plan, bounds), H, lines, [0.2, 0.2], PX), [], 'the quick sheet: outside the map box');
// topmost first: a symbol drawn after the wall, over it, comes first
const over: SheetLine = { id: 's2', kind: 'sym-stal', closed: false, points: [[0, 0, 0], [0, 0.5, 0]] };
eq(sheetHits(storedWindows([main]), H, [wall, over], [3, 2.5], PX), ['s2', 'w1'], 'what is drawn last is picked first');

// the round trip: where the sheet DRAWS a line's point (drawSheet / drawStoredSheet: P(to(x, y)) with P(p) = [p.x * px,
// H - p.y * px] and H = h * px, `to` the transform sheet-draw.ts uses), turned back into paper inches the way the Sheet panel turns a
// pointer (paperAt: [sx / k, h - sy / k]), is a click that hits that line
const drawnAt = (to: (x: number, y: number) => [number, number], h: number, px: number, x: number, y: number): [number, number] => {
  const [ix, iy] = to(x, y);
  return [ix * px, h * px - iy * px];
};
const pointerAt = (h: number, px: number, s: [number, number]): [number, number] => [s[0] / px, h - s[1] / px];
const drawnLine: SheetLine = { id: 'd1', kind: 'ledge', closed: false, points: [[-12, -3, 0], [4, 2, 0], [14, 1, 0]] };
for (const zoom of [37, 100, 260]) {
  const s = drawnAt(mapTransform(plan, bounds), H, zoom, 4, 2); // a fit point of the line, drawn on the quick sheet
  eq(sheetHits(quickWindows(plan, bounds), H, [drawnLine], pointerAt(H, zoom, s), zoom), ['d1'], `quick sheet at ${zoom} px/in: a click on the drawn line hits it`);
  eq(sheetHits(quickWindows(plan, bounds), H, [drawnLine], pointerAt(H, zoom, [s[0], s[1] - 20]), zoom), [], `quick sheet at ${zoom} px/in: 20 px above it misses`);
  const f = frame('t', [1, 1, 9, 7], { center: [2, 1], k: 0.2, twist: 33 });
  const t = drawnAt(frameTransform(f), H, zoom, 14, 1); // the line's last point, through a turned frame
  eq(sheetHits(storedWindows([f]), H, [drawnLine], pointerAt(H, zoom, t), zoom), ['d1'], `turned frame at ${zoom} px/in: a click on the drawn line hits it`);
}

if (failed) process.exit(1);
console.log('sheet hit: ok');
