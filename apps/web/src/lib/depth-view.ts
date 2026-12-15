// Depth in clips without a browser in it (spec Part G): the depth file's path beside its clip, depth colour (viridis:
// yellow near, purple far), the scale in the chosen units, a measurement in words with its uncertainty ("estimated"
// wherever ARCore's guess is shown), the panel's line, the badges and the remembered Depth switch. The file format
// and the maths are in crates/cave-depth.
import { formatLength, type Units } from './units.ts';

/** Where depth colour starts (yellow) and ends (purple), metres. */
export const DEPTH_NEAR = 0.5;
export const DEPTH_FAR = 8;

const DEPTH_PATH = /^images\/[0-7][0-9A-HJKMNP-TV-Z]{25}(-[0-9a-f]{8})?\.depth$/;
/** True for a depth file's package path and store key: `images/<photo id>.depth`. */
export const isDepthPath = (path: string): boolean => DEPTH_PATH.test(path);
/** The depth file beside a clip: the clip's path with `.depth` for its extension. */
export const depthPathOf = (clipPath: string): string => clipPath.replace(/\.[^./]+$/, '.depth');

/** The source of a clip's depth (crates/cave-depth `Source`). */
export type DepthSource = 'lidar' | 'estimated';
/** A measurement (crates/cave-depth `Measure`). */
export interface DepthMeasure {
  source: DepthSource;
  frame_time: number;
  a: number;
  a_sigma: number;
  b: number | null;
  b_sigma: number | null;
  between: number | null;
  between_sigma: number | null;
}

const STOPS: [number, number, number][] = [
  [68, 1, 84], [72, 40, 120], [62, 74, 137], [49, 104, 142], [38, 130, 142], [31, 158, 137], [53, 183, 121], [109, 205, 89], [253, 231, 37],
];
/** Viridis at `k` (0 purple … 1 yellow), as [r, g, b]. */
export function viridis(k: number): [number, number, number] {
  const x = Math.max(0, Math.min(1, k)) * (STOPS.length - 1);
  const i = Math.min(STOPS.length - 2, Math.floor(x));
  const f = x - i;
  return [0, 1, 2].map((c) => Math.round(STOPS[i][c] + (STOPS[i + 1][c] - STOPS[i][c]) * f)) as [number, number, number];
}

/** Steps in the colour table: finer than a viridis stop's 8 bits of change, so the table matches `viridis` within 2. */
const TABLE_STEPS = 1024;
let table: Uint8Array | null = null;
/** viridis from near (0) to far (TABLE_STEPS - 1), rgb, worked out once. */
function colourTable(): Uint8Array {
  if (table) return table;
  table = new Uint8Array(TABLE_STEPS * 3);
  for (let i = 0; i < TABLE_STEPS; i++) table.set(viridis(1 - i / (TABLE_STEPS - 1)), i * 3);
  return table;
}

/** A depth frame (millimetres, 0 = none) as RGBA: near yellow, far purple, holes see-through; `alpha` for the rest. The
 *  default is a see-through tint (about 43 %): the picture shows through it, as Nathan chose. Coloured through a table,
 *  into `out` when given (reused while a clip plays): nothing is made per pixel, since on a phone that made the player
 *  stutter and drift. */
export function depthImage(mm: Uint16Array, w: number, h: number, alpha = 110, out?: Uint8ClampedArray<ArrayBuffer>): Uint8ClampedArray<ArrayBuffer> {
  const n = w * h;
  const img = out && out.length === n * 4 ? out : new Uint8ClampedArray(n * 4);
  const lut = colourTable();
  const near = DEPTH_NEAR * 1000;
  const span = (DEPTH_FAR - DEPTH_NEAR) * 1000;
  const top = TABLE_STEPS - 1;
  for (let i = 0, o = 0; i < n; i++, o += 4) {
    const d = mm[i];
    if (!d) {
      img[o + 3] = 0;
      continue;
    }
    let k = ((d - near) / span) * top;
    k = k < 0 ? 0 : k > top ? top : k;
    const t = (k + 0.5) | 0;
    img[o] = lut[t * 3];
    img[o + 1] = lut[t * 3 + 1];
    img[o + 2] = lut[t * 3 + 2];
    img[o + 3] = alpha;
  }
  return img;
}

/** The scale's labels: near, middle (3 m) and far, in the chosen units. */
export function scaleLabels(units: Units): string[] {
  const one = (m: number) => formatLength(m, units, units === 'imperial' || m < 1 ? 1 : 0);
  return [one(DEPTH_NEAR), one(3), `${one(DEPTH_FAR)}+`];
}

/** An uncertainty in words: centimetres or inches when small. */
export function sigmaText(s: number, units: Units): string {
  if (units === 'imperial') return s < 0.3048 ? `${Math.round(s / 0.0254)} in` : formatLength(s, units, 1);
  return s < 1 ? (s < 0.1 ? `${Math.round(s * 100)} cm` : formatLength(s, units, 1)) : formatLength(s, units, 1);
}

const len = (m: number, units: Units) => formatLength(m, units, 1);

/** A measurement's words: the labels at the picks, the one between them, and the line under the clip. */
export function measureWords(m: DepthMeasure, units: Units): { aLabel: string; bLabel: string; mid: string; line: string } {
  const est = m.source === 'estimated';
  const about = est ? '≈ ' : '';
  const tail = est ? ' (estimated)' : '';
  const aLabel = `${about}${len(m.a, units)} away`;
  const bLabel = m.b === null ? '' : `${about}${len(m.b, units)} away`;
  if (m.between === null) return { aLabel, bLabel, mid: '', line: `Distance: ${about}${len(m.a, units)} · ± ${sigmaText(m.a_sigma, units)}${tail}` };
  return { aLabel, bLabel, mid: `${about}width ${len(m.between, units)}`, line: `Width: ${about}${len(m.between, units)} · ± ${sigmaText(m.between_sigma ?? 0, units)}${tail}` };
}

const clock = (s: number) => {
  const r = Math.round(s);
  return `${Math.floor(r / 60)}:${String(r % 60).padStart(2, '0')}`;
};
/** The Photos panel's line for a saved measurement: `chamber width 3.6 m (0:11)` (the value worked out again from the depth). */
export function measureListLine(label: string, m: DepthMeasure | null, at: number, units: Units): string {
  const value = m === null ? '(no depth here)' : m.between !== null ? measureWords(m, units).mid : measureWords(m, units).aLabel;
  return `${[label.trim(), value].filter(Boolean).join(' ')} (${clock(at)})`;
}

/** How a clip is placed (crates/cave-photo `place::ClipPlace`, with `origin` and `first_card` from the door). */
export interface ClipPlace {
  by_cards: boolean;
  station: string | null;
  label: string;
  used: { word: string; station: string; label: string; off_m: number }[];
  residual_m: number;
  dropped: string[];
  why: string;
  origin?: [number, number, number];
  first_card?: number | null;
  /** Its direction is known: by the cards, a north-aligned frame (iPhone) or the heading measured when it started
   *  (Android). False with no heading at all (as on a pitch): its points are not placed. */
  direction?: boolean;
}

/** How much paler a clip's points are drawn when only the compass places them (or before a playing clip's first card):
 *  this share of their normal opacity, in the 3D view, Profile and Cross Section alike. */
export const FAINT_OPACITY = 0.35;
/** A clip cloud's opacity: `normal`, or `FAINT_OPACITY` of it when faint. */
export const cloudOpacity = (normal: number, faint: boolean): number => (faint ? normal * FAINT_OPACITY : normal);

/** The short note beside a clip's name: '' when its cards place it, 'no direction measured' when it has no heading
 *  (no points are placed: no bearing is invented), else 'placed by compass'. */
export function clipPlaceNote(p: ClipPlace | null | undefined): string {
  if (!p || p.by_cards) return '';
  return p.direction === false ? 'no direction measured' : 'placed by compass';
}

/** The sheet's lines about placement: by cards (with how well they agree), or by the compass and why; `sub` is a warning
 *  only (empty when the cards place it). */
export function placeWords(p: ClipPlace, standingLabel: string): { head: string; sub: string; stationNote: string; extra: string[] } {
  if (p.by_cards) {
    const cm = Math.max(1, Math.round(p.residual_m * 100));
    return {
      head: `Placed by cards: ${p.used.map((u) => `${u.label} (${u.word})`).join(', ')} · cards agree within ${cm} cm`,
      sub: '', // placed by the cards is the normal case: nothing to warn about
      stationNote: p.label && standingLabel && p.label !== standingLabel ? `from the CURRENT card, you were at ${standingLabel}` : 'from the CURRENT card',
      extra: p.dropped,
    };
  }
  return {
    head: `Placed by compass at ${p.label || standingLabel} (standing station): ${p.why}.`,
    sub: p.direction === false ? 'No direction measured: depth points are not placed in the survey.' : 'Direction is approximate; depth points are placed by the compass (drawn paler).',
    stationNote: '',
    extra: p.dropped,
  };
}

/** Colours for a clip's points (x y z d per point, as `clip_cloud` gives them) by distance from the camera: rgb 0–1 per point. */
export function cloudColours(xyzd: Float32Array): Float32Array {
  const n = Math.floor(xyzd.length / 4);
  const out = new Float32Array(n * 3);
  for (let i = 0; i < n; i++) {
    const d = xyzd[i * 4 + 3];
    const [r, g, b] = viridis(1 - (Math.min(DEPTH_FAR, Math.max(DEPTH_NEAR, d)) - DEPTH_NEAR) / (DEPTH_FAR - DEPTH_NEAR));
    out.set([r / 255, g / 255, b / 255], i * 3);
  }
  return out;
}

/** The badge a clip with depth carries. */
export const depthBadge = (source: DepthSource): string => (source === 'lidar' ? 'Depth · LiDAR' : 'Depth · estimated');

/** The part of `localStorage` used here (passed in, so this runs in node). */
interface SwitchStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}
const DEPTH_KEY = 'cavecad.clipDepth';
/** Whether depth colour is shown on this device (off unless the person turned it on). */
export function depthOn(storage: SwitchStorage | null): boolean {
  try {
    return storage?.getItem(DEPTH_KEY) === '1';
  } catch {
    return false;
  }
}
/** Remembers the person's choice for depth colour on this device. */
export function setDepthOn(storage: SwitchStorage | null, on: boolean): void {
  try {
    storage?.setItem(DEPTH_KEY, on ? '1' : '0');
  } catch {
    /* not remembered */
  }
}

/** How far a clip's cloud has snapped from its compass placement onto its card placement at `t` seconds (0 to 1):
 *  eased over `dur` seconds from the first card's acceptance; 1 when there is no compass stage. */
export function snapEase(t: number, firstCard: number | null, dur = 0.6): number {
  if (firstCard === null) return 1;
  const k = Math.max(0, Math.min(1, (t - firstCard) / dur));
  return k * k * (3 - 2 * k);
}

/** Whether a playing clip's points are drawn faint at `t` seconds: always when the cards do not place it (the compass
 *  places them, approximately), and before its first card is accepted when they do (faint until the first card). */
export function playingFaint(t: number, firstCard: number | null, byCards: boolean): boolean {
  return !byCards || (firstCard !== null && t < firstCard);
}

/** Where a playing clip's camera mark looks: its true heading and tilt (level when the tilt is unknown), or null when
 *  the heading is unknown (a pitch has no bearing, so the mark is drawn without a direction rather than due north). */
export function cameraAim(heading: number | null, tilt: number | null): { heading: number; tilt: number } | null {
  return heading === null ? null : { heading, tilt: tilt ?? 0 };
}

/** The share of a clip's points to draw: thinned (15 %) until the view is close (60 px a metre at the clip), then all. */
export const zoomKeep = (pxPerMetre: number): number => (pxPerMetre > 60 ? 1 : 0.15);

const RAD = Math.PI / 180;
/** Points (x y z d, relative to the clip's station) as Profile positions (s, z per point): along the passage bearing
 *  `bearing` from the station's `s` and `z`. A station with no bearing (a pitch) puts them straight up and down. */
export function profileDots(xyzd: Float32Array, bearing: number | null, s: number, z: number): Float32Array {
  const n = Math.floor(xyzd.length / 4);
  const out = new Float32Array(n * 2);
  const [fx, fy] = bearing === null ? [0, 0] : [Math.sin(bearing * RAD), Math.cos(bearing * RAD)];
  for (let i = 0; i < n; i++) {
    out[i * 2] = s + xyzd[i * 4] * fx + xyzd[i * 4 + 1] * fy;
    out[i * 2 + 1] = z + xyzd[i * 4 + 2];
  }
  return out;
}

/** Points (x y z d, relative to the station) in the Cross Section at that station (across to the right, up), keeping
 *  only a 1 m slice along the passage. A station with no bearing (a pitch) has no "across", and none is invented:
 *  no dots (CLAUDE.md, Plumbline Pit). */
export function sectionDots(xyzd: Float32Array, bearing: number | null, half = 0.5): Float32Array {
  if (bearing === null || !Number.isFinite(bearing)) return new Float32Array(0);
  const b = bearing * RAD;
  const [fx, fy, rx, ry] = [Math.sin(b), Math.cos(b), Math.cos(b), -Math.sin(b)];
  const out: number[] = [];
  for (let i = 0; i + 3 < xyzd.length; i += 4) {
    const along = xyzd[i] * fx + xyzd[i + 1] * fy;
    if (Math.abs(along) > half) continue;
    out.push(xyzd[i] * rx + xyzd[i + 1] * ry, xyzd[i + 2]);
  }
  return new Float32Array(out);
}
