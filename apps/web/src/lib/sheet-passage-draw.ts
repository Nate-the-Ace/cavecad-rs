// The passage on a sheet: the floor filled flat, by depth or by height, the paper texture, and how one passage is
// drawn where it crosses over another (Gap, Dashed, Shadow, Covers). Sheets only; the working views never call this.
//
// Order (docs/superpowers/specs/2026-12-23-sheet-passage-design.md, Web): the texture over the whole paper
// (`drawPaperTexture`, by the caller, once after the paper, and `drawPaperBacking` over furniture backings) -> in each plan frame: rock speckle kept off the floor ->
// lower floor fill (every triangle not over another passage) -> lower walls (dashed and lighter, or broken by a paper
// band along the upper walls) -> the upper floor's shadow on the lower floor beside it -> paper over the upper floor
// (Covers) -> upper floor fill (the triangles over another passage, `tri_covers`) -> upper walls. The caller draws
// everything else (legs, sketched lines, masks, stamps, furniture) after.
//
// Each fill region is drawn as a handful of Path2D fills (one per colour step), into an offscreen layer that is then
// laid on the sheet at the fill's opacity, so overlapping triangles never darken and the edge shade stays on the floor.
// The paths are built once per floor and look, in metres, and laid through each frame's transform.

import type { Look } from './ink';
import type { Scene, SheetLook, SheetPassage } from './engine';
import type { Units } from './units';

/** What a sheet needs to draw the passage: the cave's sheet look, its floor in plan (null when not needed), the
 * length units for the key, and the seed for the paper texture. */
export interface PassageArt {
  look: SheetLook;
  passage: SheetPassage | null;
  units: Units;
  seed: number;
}

/** The paper texture seed: a constant, so the same cave prints the same texture every time (C4). */
export const TEXTURE_SEED = 0x5eed;

/** How many colour steps a depth or height fill is drawn in (one fill call each per region). */
export const FILL_STEPS = 32;

/**
 * A cheap fingerprint of what the passage floor is made from: the survey legs, the walls and the measured LRUDs of
 * the scene the sheet draws anyway. The engine has no revision that counts only survey and geometry changes
 * (`revision()` and `cave.version` move with every style edit, drawn line and sheet change too), so the floor is
 * keyed on this instead: a style or sheet edit leaves it alone, a moved station or a new wall reading recomputes it.
 */
export function geometryKey(scene: Pick<Scene, 'legs' | 'walls' | 'lrud'>): string {
  let h = 2166136261;
  let n = 0;
  const add = (v: number) => {
    h = Math.imul(h ^ (Math.round(v * 1000) | 0), 16777619);
    n++;
  };
  const pt = (p: readonly number[]) => {
    add(p[0]);
    add(p[1]);
    add(p[2] ?? 0);
  };
  for (const l of scene.legs) {
    pt(l.from);
    pt(l.to);
  }
  for (const w of scene.walls) {
    add(w.length);
    for (const p of w) pt(p);
  }
  for (const r of scene.lrud ?? []) {
    pt(r.from);
    pt(r.to);
  }
  return `${n}|${(h >>> 0).toString(36)}`;
}

// ---------------------------------------------------------------------------------------------------------------
// colours

const clamp01 = (t: number): number => (t < 0 ? 0 : t > 1 ? 1 : Number.isFinite(t) ? t : 0);
const hex2 = (v: number): string => Math.round(Math.min(255, Math.max(0, v))).toString(16).padStart(2, '0');
const rgbHex = (r: number, g: number, b: number): string => `#${hex2(r)}${hex2(g)}${hex2(b)}`;

/** `#rgb` or `#rrggbb` as [r, g, b] 0..255 (black when it cannot be read). */
export function parseHex(hex: string): [number, number, number] {
  let s = (hex || '').trim().replace(/^#/, '');
  if (s.length === 3) s = s.split('').map((c) => c + c).join('');
  if (!/^[0-9a-fA-F]{6}$/.test(s)) return [0, 0, 0];
  const n = parseInt(s, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

const toLin = (c: number): number => {
  const v = c / 255;
  return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
};
const fromLin = (v: number): number => 255 * (v <= 0.0031308 ? v * 12.92 : 1.055 * Math.pow(v, 1 / 2.4) - 0.055);

/** A colour as the grey of the same lightness (the same relative luminance), for black-and-white printing. */
export function toGrey(hex: string): string {
  const [r, g, b] = parseHex(hex);
  const y = 0.2126 * toLin(r) + 0.7152 * toLin(g) + 0.0722 * toLin(b);
  const v = fromLin(y);
  return rgbHex(v, v, v);
}

/** HSL (h degrees, s and l 0..1) as `#rrggbb`. */
export function hslHex(h: number, s: number, l: number): string {
  const k = (n: number) => (n + h / 30) % 12;
  const a = s * Math.min(l, 1 - l);
  const f = (n: number) => l - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1)));
  return rgbHex(f(0) * 255, f(8) * 255, f(4) * 255);
}

/** The fill colour at `t` along the floor range (0 the lowest floor, 1 the highest). Depth: a grey ramp, pale high
 * to dark deep, so it prints in black and white. Height: blue low to warm high, the hues of the working views'
 * elevation colours (viewport/theme.ts `elevationColor`). */
export function rampColor(mode: 'depth' | 'height', t: number): string {
  const u = clamp01(t);
  if (mode === 'depth') {
    const v = 60 + 170 * u;
    return rgbHex(v, v, v);
  }
  return hslHex(220 - 200 * u, 0.75, 0.58);
}

/** Where `z` lies in the floor range, 0 (lowest) to 1 (highest); 0.5 when the range is flat. */
export function rangeT(z: number, range: [number, number]): number {
  const span = range[1] - range[0];
  return span > 1e-9 ? clamp01((z - range[0]) / span) : 0.5;
}

// ---------------------------------------------------------------------------------------------------------------
// light and shadow

/** The shadow's offset on the paper for light coming from `lightDeg` (0 top, 90 right, 315 top left), `dist` long,
 * in canvas axes (x right, y down): the shadow falls away from the light. */
export function lightOffset(lightDeg: number, dist: number): [number, number] {
  const a = ((lightDeg + 180) * Math.PI) / 180;
  const r = (v: number) => {
    const q = Math.round(v * 1e9) / 1e9;
    return q === 0 ? 0 : q; // no -0
  };
  return [r(Math.sin(a) * dist), r(-Math.cos(a) * dist)];
}

/** How far the shadow is offset, paper millimetres. */
export const SHADOW_OFFSET_MM = 1.5;

/** The shadow's blur for softness 1..12, paper millimetres. */
export function shadowBlurMm(soft: number): number {
  const s = Number.isFinite(soft) ? Math.min(12, Math.max(1, soft)) : 5;
  return s * 0.3;
}

// ---------------------------------------------------------------------------------------------------------------
// textures (procedural, seeded)

/** A small seeded random number generator (mulberry32): the same seed gives the same numbers. */
export function seededRandom(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** One mark of a texture tile, in paper millimetres inside the tile. */
export type TextureMark =
  | { t: 'dot'; x: number; y: number; r: number; a: number; c: string }
  | { t: 'blob'; x: number; y: number; r: number; a: number; c: string }
  | { t: 'line'; x1: number; y1: number; x2: number; y2: number; w: number; a: number; c: string };

/** A repeating texture tile: its size (paper mm), an even tint over it, and its marks. */
export interface TextureTile {
  size: number;
  base: { c: string; a: number } | null;
  marks: TextureMark[];
}

export type TextureKind = SheetLook['texture'];

/** The tile for a texture, made from `seed` (the same seed, the same tile); null for none. */
export function textureTile(kind: TextureKind, seed: number): TextureTile | null {
  const rnd = seededRandom((seed ^ hashKind(kind)) >>> 0);
  const marks: TextureMark[] = [];
  switch (kind) {
    case 'grain': {
      const size = 16;
      for (let i = 0; i < 700; i++) marks.push({ t: 'dot', x: rnd() * size, y: rnd() * size, r: 0.035 + rnd() * 0.05, a: 0.05 + rnd() * 0.08, c: '#000000' });
      return { size, base: null, marks };
    }
    case 'wash':
    case 'parchment': {
      // only the fine part repeats (fibres and specks a few millimetres across, on a tile too big to see repeat);
      // the soft blotches and the darker edges are one sheet-size layer (`paperMottle`), so nothing tiles
      const size = 24;
      const strong = kind === 'parchment';
      const c = strong ? '#6b5030' : '#7a6448';
      for (let i = 0; i < (strong ? 260 : 140); i++) marks.push({ t: 'dot', x: rnd() * size, y: rnd() * size, r: 0.04 + rnd() * 0.07, a: 0.03 + rnd() * (strong ? 0.05 : 0.035), c });
      for (let i = 0; i < (strong ? 36 : 14); i++) {
        const x = rnd() * size;
        const y = rnd() * size;
        const len = 0.6 + rnd() * 1.6;
        const ang = rnd() * Math.PI;
        marks.push({ t: 'line', x1: x, y1: y, x2: x + Math.cos(ang) * len, y2: y + Math.sin(ang) * len, w: 0.06, a: 0.04 + rnd() * 0.04, c });
      }
      return { size, base: null, marks };
    }
    case 'linen': {
      // threads every half millimetre; lines wrap round the tile's edges like the dots, so the thread on the edge
      // is whole on both sides of a seam
      const size = 6;
      const step = 0.5;
      for (let v = 0; v < size - 1e-9; v += step) {
        marks.push({ t: 'line', x1: v, y1: 0, x2: v, y2: size, w: 0.12, a: 0.03 + rnd() * 0.025, c: '#000000' });
        marks.push({ t: 'line', x1: 0, y1: v, x2: size, y2: v, w: 0.12, a: 0.03 + rnd() * 0.025, c: '#000000' });
      }
      return { size, base: null, marks };
    }
    case 'grid': {
      // one line each way on the tile's edge: wrapped, it is drawn whole at both edges and meets the next tile's
      const size = 5;
      marks.push({ t: 'line', x1: 0, y1: 0, x2: 0, y2: size, w: 0.12, a: 0.28, c: '#4a7fb5' });
      marks.push({ t: 'line', x1: 0, y1: 0, x2: size, y2: 0, w: 0.12, a: 0.28, c: '#4a7fb5' });
      return { size, base: null, marks };
    }
    case 'rock': {
      const size = 40;
      for (let i = 0; i < 110; i++) {
        const x = rnd() * size;
        const y = rnd() * size;
        const len = 0.15 + rnd() * 0.5;
        const ang = (rnd() - 0.5) * 1.2;
        marks.push({ t: 'line', x1: x, y1: y, x2: x + Math.cos(ang) * len, y2: y + Math.sin(ang) * len, w: 0.14, a: 0.35 + rnd() * 0.25, c: '#555555' });
      }
      return { size, base: null, marks };
    }
    default:
      return null;
  }
}

function hashKind(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return h >>> 0;
}

/** A sheet-size layer of a texture's large-scale variation: RGBA cells `cellMm` paper millimetres square, `cols` by
 * `rows`, from the margin box's top left corner. Drawn scaled up (smoothed) over the whole margin box once. */
export interface PaperMottle {
  cols: number;
  rows: number;
  cellMm: number;
  data: Uint8ClampedArray;
}

/** Seeded lattice value in [0, 1) at integer point (x, y) (no period: every lattice point is hashed on its own). */
function latticeValue(x: number, y: number, seed: number): number {
  let h = Math.imul(x | 0, 0x27d4eb2d) ^ Math.imul(y | 0, 0x165667b1) ^ seed;
  h = Math.imul(h ^ (h >>> 15), 0x85ebca6b);
  h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

/** Smooth value noise in [0, 1) at (x, y), lattice units. */
function valueNoise(x: number, y: number, seed: number): number {
  const ix = Math.floor(x);
  const iy = Math.floor(y);
  const fx = x - ix;
  const fy = y - iy;
  const sx = fx * fx * (3 - 2 * fx);
  const sy = fy * fy * (3 - 2 * fy);
  const a = latticeValue(ix, iy, seed);
  const b = latticeValue(ix + 1, iy, seed);
  const c = latticeValue(ix, iy + 1, seed);
  const d = latticeValue(ix + 1, iy + 1, seed);
  return a + (b - a) * sx + (c - a) * sy + (a - b - c + d) * sx * sy;
}

const smooth = (e0: number, e1: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - e0) / (e1 - e0)));
  return t * t * (3 - 2 * t);
};

/**
 * The large-scale layer of `kind` for a margin box `wMm` by `hMm` paper millimetres (parchment: a warm tint, gentle
 * mottling and darker edges; wash: a soft uneven tint), made from `seed`, in greys for black and white. Null for
 * textures without one. Value noise over the whole box, so nothing repeats; the same inputs, the same layer.
 */
export function paperMottle(kind: TextureKind, seed: number, wMm: number, hMm: number, bw: boolean): PaperMottle | null {
  if (kind !== 'parchment' && kind !== 'wash') return null;
  if (!(wMm > 0) || !(hMm > 0)) return null;
  const strong = kind === 'parchment';
  const cellMm = Math.max(2, Math.max(wMm, hMm) / 768);
  const cols = Math.ceil(wMm / cellMm) + 1;
  const rows = Math.ceil(hMm / cellMm) + 1;
  const s = (seed ^ hashKind(kind) ^ 0x9e3779b9) >>> 0;
  const rgb = (hex: string): [number, number, number] => parseHex(bw ? toGrey(hex) : hex);
  const tint = rgb('#efe0bd');
  const blot = rgb(strong ? '#8a6a3a' : '#8c7350');
  const data = new Uint8ClampedArray(cols * rows * 4);
  // octaves: wavelengths in mm and weights
  const oct: [number, number][] = strong ? [[90, 0.5], [36, 0.32], [14, 0.18]] : [[60, 0.5], [24, 0.33], [9, 0.17]];
  for (let j = 0; j < rows; j++) {
    const y = j * cellMm;
    for (let i = 0; i < cols; i++) {
      const x = i * cellMm;
      let n = 0;
      oct.forEach(([L, wgt], k) => (n += wgt * valueNoise(x / L, y / L, (s + k * 0x632be5ab) >>> 0)));
      // premultiplied "over" of: tint (parchment), blotches, darker edges (parchment)
      let r = 0, g = 0, b = 0, a = 0;
      const over = (c: [number, number, number], al: number) => {
        r = c[0] * al + r * (1 - al);
        g = c[1] * al + g * (1 - al);
        b = c[2] * al + b * (1 - al);
        a = al + a * (1 - al);
      };
      if (strong) {
        over(tint, 0.2 + 0.08 * n);
        over(blot, 0.1 * smooth(0.35, 0.8, n));
        const d = Math.min(x, y, wMm - x, hMm - y);
        const e = 1 - smooth(0, 28, d);
        over(blot, 0.17 * e * e * (0.65 + 0.7 * n));
      } else {
        over(blot, 0.015 + 0.06 * smooth(0.3, 0.85, n));
      }
      const o = (j * cols + i) * 4;
      data[o] = a > 0 ? r / a : 0;
      data[o + 1] = a > 0 ? g / a : 0;
      data[o + 2] = a > 0 ? b / a : 0;
      data[o + 3] = a * 255;
    }
  }
  return { cols, rows, cellMm, data };
}

// ---------------------------------------------------------------------------------------------------------------
// floor regions

/** One colour step of a fill region: its colour and the triangles (indices into `tris`) drawn in it. */
export interface FillBin {
  color: string;
  tris: number[];
}

/** The floor split for drawing: `upper` are the triangles lying over another passage (the upper side of a crossing,
 * `tri_covers`), `lower` all the rest (drawn first, the upper ones over them), each in colour steps; `under` are
 * the triangles beneath another passage (`tri_under`, where Gap breaks the lower walls). */
export interface PassageRegions {
  under: number[];
  lower: number[];
  upper: number[];
  lowerBins: FillBin[];
  upperBins: FillBin[];
}

/** The colour a flat fill is drawn in (as grey in black and white). */
export function flatColor(look: SheetLook, bw: boolean): string {
  return bw ? toGrey(look.fillColor) : look.fillColor;
}

/** Splits the floor into the lower and upper regions and each into colour steps for the look's fill mode. */
export function passageRegions(p: SheetPassage, look: SheetLook, bw: boolean): PassageRegions {
  const under: number[] = [];
  const lower: number[] = [];
  const upper: number[] = [];
  for (let i = 0; i < p.tris.length; i++) {
    if (p.tri_under[i]) under.push(i);
    (p.tri_covers?.[i] ? upper : lower).push(i);
  }
  const mode = look.fillMode;
  const bins = (idx: number[]): FillBin[] => {
    if (mode === 'none' || !idx.length) return [];
    if (mode === 'flat') return [{ color: flatColor(look, bw), tris: idx }];
    const steps: number[][] = Array.from({ length: FILL_STEPS }, () => []);
    for (const i of idx) {
      const t = rangeT(p.tri_z[i] ?? p.z_range[0], p.z_range);
      steps[Math.min(FILL_STEPS - 1, Math.floor(t * FILL_STEPS))].push(i);
    }
    const out: FillBin[] = [];
    steps.forEach((tris, s) => {
      if (!tris.length) return;
      const c = rampColor(mode, (s + 0.5) / FILL_STEPS);
      out.push({ color: bw ? toGrey(c) : c, tris });
    });
    return out;
  };
  return { under, lower, upper, lowerBins: bins(lower), upperBins: bins(upper) };
}

/** The bits of a path a region builder uses (Path2D and canvas contexts both have them). */
export interface PathSink {
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  closePath(): void;
}

/** Adds the triangles `idx` of `tris` to `path` in canvas pixels, each wound the same way (so overlapping triangles
 * add up under the nonzero rule instead of cutting holes). Returns how many it added. */
export function addTris(path: PathSink, tris: SheetPassage['tris'], idx: number[], toPx: (x: number, y: number) => [number, number]): number {
  let n = 0;
  for (const i of idx) {
    const t = tris[i];
    if (!t) continue;
    const a = toPx(t[0][0], t[0][1]);
    let b = toPx(t[1][0], t[1][1]);
    let c = toPx(t[2][0], t[2][1]);
    if ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) < 0) [b, c] = [c, b];
    path.moveTo(a[0], a[1]);
    path.lineTo(b[0], b[1]);
    path.lineTo(c[0], c[1]);
    path.closePath();
    n++;
  }
  return n;
}

/** Adds wall pieces (over or under) to `path` as open polylines. Returns how many it added. */
export function addWalls(path: PathSink, walls: SheetPassage['walls'], under: boolean | null, toPx: (x: number, y: number) => [number, number]): number {
  let n = 0;
  for (const w of walls) {
    if (under !== null && w.under !== under) continue;
    if (w.pts.length < 2) continue;
    w.pts.forEach((p, i) => {
      const [x, y] = toPx(p[0], p[1]);
      if (i === 0) path.moveTo(x, y);
      else path.lineTo(x, y);
    });
    n++;
  }
  return n;
}

/** True when the sheet look needs the floor at all (a fill, an overlap switch, or rock speckle to keep off it). */
export function needsPassage(look: SheetLook): boolean {
  return usesPassage(look) || look.texture === 'rock';
}

/** True when the floor is drawn or the walls are split into over and under pieces. */
export function usesPassage(look: SheetLook): boolean {
  const o = look.overlap;
  return look.fillMode !== 'none' || o.gap || o.dashed || o.shadow || o.covers;
}

// ---------------------------------------------------------------------------------------------------------------
// drawing (canvas)

type Canvasish = HTMLCanvasElement | OffscreenCanvas;
type Ctx2D = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;

/** Makes an offscreen canvas (tests in Node swap in their own). */
let makeCanvas: (w: number, h: number) => Canvasish | null = (w, h) => {
  if (typeof OffscreenCanvas !== 'undefined') return new OffscreenCanvas(w, h);
  if (typeof document !== 'undefined') {
    const c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    return c;
  }
  return null;
};
/** Swaps how offscreen canvases are made (for measuring in Node). */
export function setCanvasMaker(f: (w: number, h: number) => unknown): void {
  makeCanvas = f as typeof makeCanvas;
}
/** Swaps how paths are made (for measuring in Node). */
let makePath: () => Path2D = () => new Path2D();
export function setPathMaker(f: () => unknown): void {
  makePath = f as typeof makePath;
}

/** Offscreen layers the size of the sheet's canvas: 0 for a fill region, 1 for the shadow. */
const layers: ({ c: Canvasish; g: Ctx2D } | null)[] = [null, null];
function layerFor(w: number, h: number, i = 0): Ctx2D | null {
  const l = layers[i];
  if (!l || l.c.width !== w || l.c.height !== h) {
    const c = makeCanvas(w, h);
    const g = c ? (c.getContext('2d') as Ctx2D | null) : null;
    layers[i] = c && g ? { c, g } : null;
  }
  return layers[i]?.g ?? null;
}

const tiles = new Map<string, Canvasish>();
function tileCanvas(kind: TextureKind, seed: number, pxPerMm: number, bw: boolean): Canvasish | null {
  const t = textureTile(kind, seed);
  if (!t) return null;
  let px = Math.max(4, Math.round(t.size * pxPerMm));
  if (px > 2048) px = 2048;
  const key = `${kind}|${seed}|${px}|${bw ? 1 : 0}`;
  const hit = tiles.get(key);
  if (hit) return hit;
  const c = makeCanvas(px, px);
  const g = c ? (c.getContext('2d') as Ctx2D | null) : null;
  if (!c || !g) return null;
  const k = px / t.size;
  const col = (s: string) => (bw ? toGrey(s) : s);
  g.scale(k, k);
  if (t.base) {
    g.globalAlpha = t.base.a;
    g.fillStyle = col(t.base.c);
    g.fillRect(0, 0, t.size, t.size);
  }
  const S = t.size;
  for (const m of t.marks) {
    g.globalAlpha = m.a;
    if (m.t === 'line') {
      // lines wrap round the tile's edges too, so a mark crossing one carries on in the next tile
      g.strokeStyle = col(m.c);
      g.lineWidth = m.w;
      const hw = m.w / 2;
      for (const ox of [-S, 0, S])
        for (const oy of [-S, 0, S]) {
          if (Math.max(m.x1, m.x2) + ox + hw < 0 || Math.max(m.y1, m.y2) + oy + hw < 0 || Math.min(m.x1, m.x2) + ox - hw > S || Math.min(m.y1, m.y2) + oy - hw > S) continue;
          g.beginPath();
          g.moveTo(m.x1 + ox, m.y1 + oy);
          g.lineTo(m.x2 + ox, m.y2 + oy);
          g.stroke();
        }
      continue;
    }
    // dots and blobs wrap round the tile's edges so it repeats without a seam
    for (const ox of [-S, 0, S])
      for (const oy of [-S, 0, S]) {
        const x = m.x + ox;
        const y = m.y + oy;
        if (x + m.r < 0 || y + m.r < 0 || x - m.r > S || y - m.r > S) continue;
        if (m.t === 'dot') {
          g.fillStyle = col(m.c);
          g.beginPath();
          g.arc(x, y, m.r, 0, Math.PI * 2);
          g.fill();
        } else {
          const gr = g.createRadialGradient(x, y, 0, x, y, m.r);
          gr.addColorStop(0, col(m.c));
          gr.addColorStop(1, 'rgba(0,0,0,0)');
          g.fillStyle = gr;
          g.fillRect(x - m.r, y - m.r, m.r * 2, m.r * 2);
        }
      }
  }
  if (tiles.size > 24) tiles.clear();
  tiles.set(key, c);
  return c;
}

/** Options for drawing the passage in one map area. */
export interface PassageDrawOpts {
  /** The paper colour (`#rrggbb`). */
  back: string;
  /** Colour sheet (false: black and white, every fill a grey). */
  colour: boolean;
  /** Canvas pixels in a paper millimetre. */
  pxPerMm: number;
  /** The survey wall's look, or null when the walls are hidden in this frame. */
  wall: Look | null;
  /** The map area, canvas pixels `[x, y, w, h]` (the caller has clipped to it): where Covers repaints the texture. */
  area: [number, number, number, number];
  /** The paper's margin box, canvas pixels, the sheet-size texture layer spans (so Covers lines up); else `area`. */
  paper?: [number, number, number, number];
}

const mottles = new Map<string, { c: Canvasish; cellMm: number } | null>();
/** The sheet-size layer as a canvas, one cell a pixel (made once per texture, seed, box size and black and white). */
function mottleCanvas(kind: TextureKind, seed: number, wMm: number, hMm: number, bw: boolean): { c: Canvasish; cellMm: number } | null {
  if (kind !== 'parchment' && kind !== 'wash') return null;
  const w = Math.round(wMm * 10) / 10;
  const h = Math.round(hMm * 10) / 10;
  const key = `${kind}|${seed}|${w}|${h}|${bw ? 1 : 0}`;
  const hit = mottles.get(key);
  if (hit !== undefined) return hit;
  let out: { c: Canvasish; cellMm: number } | null = null;
  const m = paperMottle(kind, seed, w, h, bw);
  const c = m ? makeCanvas(m.cols, m.rows) : null;
  const g = c ? (c.getContext('2d') as Ctx2D | null) : null;
  if (m && c && g) {
    const img = g.createImageData(m.cols, m.rows);
    img.data.set(m.data);
    g.putImageData(img, 0, 0);
    out = { c, cellMm: m.cellMm };
  }
  if (mottles.size > 8) mottles.clear();
  mottles.set(key, out);
  return out;
}

/** Paints the texture `kind` over `area` (canvas pixels `[x, y, w, h]`): the sheet-size layer (parchment's and
 * wash's blotches, parchment's darker edges) laid over `edge` (the paper's margin box), then the fine repeating tile
 * anchored at the canvas origin, so every piece painted at the same transform lines up with the rest of the sheet. */
function paintTexture(g: CanvasRenderingContext2D, kind: TextureKind, seed: number, colour: boolean, pxPerMm: number, area: [number, number, number, number], edge: [number, number, number, number] | null): void {
  const [x, y, w, h] = area;
  const box = edge ?? area;
  g.save();
  g.beginPath();
  g.rect(x, y, w, h);
  g.clip();
  const big = mottleCanvas(kind, seed, box[2] / pxPerMm, box[3] / pxPerMm, !colour);
  if (big) {
    const k = big.cellMm * pxPerMm;
    g.imageSmoothingEnabled = true;
    if ('imageSmoothingQuality' in g) g.imageSmoothingQuality = 'high';
    g.drawImage(big.c as CanvasImageSource, box[0], box[1], big.c.width * k, big.c.height * k);
  }
  const tile = tileCanvas(kind, seed, pxPerMm, !colour);
  const pat = tile ? g.createPattern(tile as CanvasImageSource, 'repeat') : null;
  if (pat) {
    g.fillStyle = pat;
    g.fillRect(x, y, w, h);
  }
  g.restore();
}

/**
 * The paper texture over `area` (canvas pixels `[x, y, w, h]`): the caller draws it once after the paper fill so it
 * covers the whole sheet inside the margins (`edge`, the margin box, which the sheet-size layer spans), and again
 * over each frame's paper backing with the same `edge`. Nothing for no texture. Rock speckle is kept off the floor in
 * each plan frame by `drawPassage`.
 */
export function drawPaperTexture(g: CanvasRenderingContext2D, look: SheetLook, seed: number, colour: boolean, pxPerMm: number, area: [number, number, number, number], edge: [number, number, number, number]): void {
  if (look.texture === 'none') return;
  paintTexture(g, look.texture, seed, colour, pxPerMm, area, edge);
}

/** The paper texture over a piece of furniture's paper backing (title block, scale bar, north arrow, key, legend),
 * lined up with the sheet's, so the backing reads as the same paper. Never rock: rock is only for the rock outside
 * the passages. */
export function drawPaperBacking(g: CanvasRenderingContext2D, look: SheetLook, seed: number, colour: boolean, pxPerMm: number, area: [number, number, number, number], edge: [number, number, number, number]): void {
  if (look.texture === 'none' || look.texture === 'rock') return;
  paintTexture(g, look.texture, seed, colour, pxPerMm, area, edge);
}

// ---------------------------------------------------------------------------------------------------------------
// paths: built once per floor and look, in metres about a local origin (so single-precision paths keep the
// millimetre), and laid into canvas pixels through each frame's transform

type ToPx = (x: number, y: number) => [number, number];

/** A floor's paths in metres, with how to build each again (where a path cannot be laid through a matrix). */
interface MetrePath {
  path: Path2D;
  build: (sink: PathSink, toPx: ToPx) => void;
}
interface FloorPaths {
  p: SheetPassage;
  key: string;
  origin: [number, number];
  regions: PassageRegions;
  all: MetrePath;
  under: MetrePath;
  lower: MetrePath;
  upper: MetrePath;
  lowerBins: { color: string; m: MetrePath }[];
  upperBins: { color: string; m: MetrePath }[];
  wallsAll: MetrePath;
  wallsUnder: MetrePath;
  wallsOver: MetrePath;
  nUnderWalls: number;
}
let floorPaths: FloorPaths | null = null;

function pathsFor(p: SheetPassage, look: SheetLook, bw: boolean): FloorPaths {
  const key = `${look.fillMode}|${look.fillColor}|${bw ? 1 : 0}`;
  if (floorPaths && floorPaths.p === p && floorPaths.key === key) return floorPaths;
  const t0 = p.tris[0]?.[0] ?? [0, 0];
  const origin: [number, number] = [t0[0], t0[1]];
  const local: ToPx = (x, y) => [x - origin[0], y - origin[1]];
  const regions = passageRegions(p, look, bw);
  const metre = (build: (sink: PathSink, toPx: ToPx) => void): MetrePath => {
    const path = makePath();
    build(path, local);
    return { path, build };
  };
  const tris = (idx: number[]) => metre((sink, to) => void addTris(sink, p.tris, idx, to));
  const walls = (under: boolean | null) => metre((sink, to) => void addWalls(sink, p.walls, under, to));
  floorPaths = {
    p,
    key,
    origin,
    regions,
    all: tris(p.tris.map((_, i) => i)),
    under: tris(regions.under),
    lower: tris(regions.lower),
    upper: tris(regions.upper),
    lowerBins: regions.lowerBins.map((b) => ({ color: b.color, m: tris(b.tris) })),
    upperBins: regions.upperBins.map((b) => ({ color: b.color, m: tris(b.tris) })),
    wallsAll: walls(null),
    wallsUnder: walls(true),
    wallsOver: walls(false),
    nUnderWalls: p.walls.filter((w) => w.under && w.pts.length >= 2).length,
  };
  return floorPaths;
}

/** Lays a floor's metre paths into canvas pixels through `toPx` (an affine map: the frame's scale, turn and place):
 * natively through a matrix where the browser can, else by building the path again in pixels. */
function layPaths(fp: FloorPaths, toPx: ToPx): (m: MetrePath) => Path2D {
  const [ox, oy] = fp.origin;
  const probe = makePath() as Path2D & { addPath?: unknown };
  if (typeof DOMMatrix !== 'undefined' && typeof probe.addPath === 'function') {
    const o = toPx(ox, oy);
    const a = toPx(ox + 1, oy);
    const b = toPx(ox, oy + 1);
    const mat = new DOMMatrix([a[0] - o[0], a[1] - o[1], b[0] - o[0], b[1] - o[1], o[0], o[1]]);
    return (m) => {
      const q = makePath();
      q.addPath(m.path, mat);
      return q;
    };
  }
  return (m) => {
    const q = makePath();
    m.build(q, toPx);
    return q;
  };
}

// ---------------------------------------------------------------------------------------------------------------
// drawing (canvas)

/** Fills one region's colour steps opaque into the offscreen layer, shades it near `walls`, and lays it on the
 * sheet at the fill's opacity. */
function drawRegionFill(g: CanvasRenderingContext2D, paths: { color: string; path: Path2D }[], walls: Path2D | null, look: SheetLook, edgeWidth: number): void {
  if (!paths.length) return;
  const W = g.canvas.width;
  const H = g.canvas.height;
  const L = W > 0 && H > 0 ? layerFor(W, H) : null;
  const op = clamp01(look.fillOpacity);
  if (!L) {
    // no offscreen canvas: straight onto the sheet at the fill's opacity
    g.save();
    g.globalAlpha = op;
    for (const q of paths) {
      g.fillStyle = q.color;
      g.fill(q.path);
    }
    g.restore();
    return;
  }
  L.setTransform(1, 0, 0, 1, 0, 0);
  L.globalCompositeOperation = 'source-over';
  L.globalAlpha = 1;
  L.clearRect(0, 0, W, H);
  L.setTransform(g.getTransform());
  const seams = paths.length > 1;
  for (const q of paths) {
    L.fillStyle = q.color;
    L.fill(q.path);
    if (seams) {
      // close the hairline seams between colour steps
      L.strokeStyle = q.color;
      L.lineWidth = 0.6 / Math.max(1e-6, g.getTransform().a);
      L.stroke(q.path);
    }
  }
  if (look.edge > 0 && walls) {
    // darker near the walls: a wide, faint dark line along this layer's walls, kept on the floor (source-atop)
    L.globalCompositeOperation = 'source-atop';
    L.strokeStyle = '#000000';
    L.globalAlpha = Math.min(1, clamp01(look.edge) * 0.45);
    L.lineWidth = edgeWidth;
    L.lineCap = 'round';
    L.lineJoin = 'round';
    L.stroke(walls);
    L.globalCompositeOperation = 'source-over';
    L.globalAlpha = 1;
  }
  g.save();
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.globalAlpha = op;
  g.drawImage(L.canvas as CanvasImageSource, 0, 0);
  g.restore();
}

function strokeWalls(g: CanvasRenderingContext2D, path: Path2D, l: Look, alpha: number, width: number, dash: number[]): void {
  g.save();
  g.strokeStyle = l.color;
  g.globalAlpha = alpha;
  g.lineWidth = width;
  g.setLineDash(dash);
  g.lineCap = 'round';
  g.lineJoin = 'round';
  g.stroke(path);
  g.restore();
}

/** Casts `shape`'s blurred shadow, offset by `[dx, dy]` canvas pixels, onto `g` (already clipped). The shape itself is
 * drawn far off to one side so only its shadow lands here. */
function castShadow(g: Ctx2D, shape: Path2D, dx: number, dy: number, blurMm: number, pxPerMm: number): void {
  const m = g.getTransform();
  const sx = Math.hypot(m.a, m.b) || 1;
  const sy = Math.hypot(m.c, m.d) || 1;
  const far = 100000 / sx;
  g.translate(-far, 0);
  g.shadowColor = 'rgba(0,0,0,0.35)';
  g.shadowBlur = 2 * blurMm * pxPerMm * sx;
  g.shadowOffsetX = (far + dx) * sx;
  g.shadowOffsetY = dy * sy;
  g.fillStyle = '#000000';
  g.fill(shape);
}

/**
 * Draws the passage in one plan frame (the caller has clipped to it and drawn the paper texture): rock speckle kept
 * off the floor, the lower floor, the lower walls, the upper floor's shadow, Covers, the upper floor and the upper
 * walls. Returns true when it drew the survey walls (or they are hidden here), false when the caller should draw
 * `scene.walls` as today (the look does not use the floor).
 */
export function drawPassage(g: CanvasRenderingContext2D, art: PassageArt, toPx: ToPx, o: PassageDrawOpts): boolean {
  const { look, passage: p } = art;
  const tex = look.texture;
  if (!p || !p.tris.length) return false;
  const bw = !o.colour;
  const fp = pathsFor(p, look, bw);
  const lay = layPaths(fp, toPx);
  if (tex === 'rock') {
    // rock speckle only outside the passage: paper over the floor
    g.save();
    g.fillStyle = o.back;
    g.fill(lay(fp.all));
    g.restore();
  }
  if (!usesPassage(look)) return false;
  const ov = look.overlap;
  const R = fp.regions;
  const underPath = lay(fp.under);
  const lowerPath = lay(fp.lower);
  const upperPath = lay(fp.upper);
  const o0 = toPx(0, 0);
  const o1 = toPx(1, 0);
  const pxPerM = Math.hypot(o1[0] - o0[0], o1[1] - o0[1]);
  const edgeWidth = 2 * Math.min(3 * o.pxPerMm, Math.max(0.8 * o.pxPerMm, 1.2 * pxPerM));
  const wl = o.wall;
  const underWalls = lay(fp.wallsUnder);
  const overWalls = lay(fp.wallsOver);
  const edgeOn = look.edge > 0 && p.walls.length > 0;

  // 1. the lower floor (shaded near every wall: its own open walls and those running beneath the upper passage)
  drawRegionFill(g, fp.lowerBins.map((b) => ({ color: b.color, path: lay(b.m) })), edgeOn ? lay(fp.wallsAll) : null, look, edgeWidth);
  // 2. the lower walls
  if (wl && fp.nUnderWalls) {
    if (ov.dashed) strokeWalls(g, underWalls, wl, wl.alpha * 0.5, wl.weight * 0.8, [1.2 * o.pxPerMm, 0.9 * o.pxPerMm]);
    else if (!ov.gap) strokeWalls(g, underWalls, wl, wl.alpha, wl.weight, wl.dash);
  }
  if (wl && ov.gap && R.under.length) {
    // a paper band along the upper walls breaks the lower walls (and fill) where the upper passage crosses
    g.save();
    g.clip(underPath);
    strokeWalls(g, overWalls, { ...wl, color: o.back }, 1, Math.max(wl.weight * 2.5, 1.0 * o.pxPerMm), []);
    g.restore();
  }
  // 3. the upper floor's shadow, cast away from the light onto the lower floor beside it (never onto the upper floor)
  if (ov.shadow && R.upper.length && R.lower.length) {
    const [dx, dy] = lightOffset(ov.light, SHADOW_OFFSET_MM * o.pxPerMm);
    const blur = shadowBlurMm(ov.soft);
    const W = g.canvas.width;
    const H = g.canvas.height;
    const S = W > 0 && H > 0 ? layerFor(W, H, 1) : null;
    if (S) {
      S.setTransform(1, 0, 0, 1, 0, 0);
      S.globalCompositeOperation = 'source-over';
      S.globalAlpha = 1;
      S.shadowColor = 'rgba(0,0,0,0)';
      S.clearRect(0, 0, W, H);
      S.setTransform(g.getTransform());
      S.save();
      S.clip(lowerPath);
      castShadow(S, upperPath, dx, dy, blur, o.pxPerMm);
      S.restore();
      // take out whatever fell under the upper floor itself
      S.globalCompositeOperation = 'destination-out';
      S.fillStyle = '#000000';
      S.fill(upperPath);
      S.globalCompositeOperation = 'source-over';
      g.save();
      g.setTransform(1, 0, 0, 1, 0, 0);
      g.drawImage(S.canvas as CanvasImageSource, 0, 0);
      g.restore();
    } else {
      g.save();
      g.clip(lowerPath);
      castShadow(g, upperPath, dx, dy, blur, o.pxPerMm);
      g.restore();
    }
  }
  // 4. Covers: paper (and its texture) under the upper floor, so the passage beneath is gone there
  if (ov.covers && R.upper.length) {
    g.save();
    g.clip(upperPath);
    g.fillStyle = o.back;
    const [x, y, w, h] = o.area;
    g.fillRect(x, y, w, h);
    if (tex !== 'none' && tex !== 'rock') paintTexture(g, tex, art.seed, o.colour, o.pxPerMm, o.area, o.paper ?? null);
    g.restore();
  }
  // 5. the upper floor (shaded only near the open walls: the walls beneath it never show through)
  drawRegionFill(g, fp.upperBins.map((b) => ({ color: b.color, path: lay(b.m) })), edgeOn ? overWalls : null, look, edgeWidth);
  // 6. the upper walls (and, with every overlap off, the lower ones drawn above as plain walls)
  if (wl) strokeWalls(g, overWalls, wl, wl.alpha, wl.weight, wl.dash);
  return true;
}
