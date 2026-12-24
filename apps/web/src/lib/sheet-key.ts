// The sheet's key to the passage fill: a ramp of ten steps with the floor range's ends labelled (in the units
// setting) and a caption above, drawn in the box the engine packed for it (a `keyramp` furniture shape). Depth wash
// draws its greys (pale high, dark deep), Height colours its blue-to-warm ramp; with no fill or a flat tint there is
// nothing to explain, so the box stays empty (it is only there because the Key is turned on).

import { formatLength, inUnits, type Units } from './units';
import { rampColor, toGrey } from './sheet-passage-draw';

/** How many steps the ramp has. */
export const KEY_STEPS = 10;

/** What the key explains: the fill mode, the floor range (metres), the units, and whether the sheet is black and white. */
export interface KeyRampInfo {
  mode: 'none' | 'flat' | 'depth' | 'height';
  range: [number, number];
  units: Units;
  bw: boolean;
}

/** The colour of step `i` of `n`, left (high) to right (low), for a depth or height key. */
export function keyColor(mode: 'depth' | 'height', i: number, bw: boolean, n = KEY_STEPS): string {
  const t = n <= 1 ? 1 : 1 - i / (n - 1);
  const c = rampColor(mode, t);
  return bw ? toGrey(c) : c;
}

/** The key's caption for a fill mode ('' when there is no key to draw). */
export function keyCaption(mode: KeyRampInfo['mode']): string {
  return mode === 'depth' ? 'DEPTH' : mode === 'height' ? 'HEIGHT' : '';
}

/** The end labels: the highest floor (left) and the lowest (right), in the units setting; a decimal when the range is small. */
export function keyLabels(range: [number, number], units: Units): { high: string; low: string } {
  const span = Math.abs(inUnits(range[1] - range[0], units));
  const digits = span < 5 ? 1 : 0;
  return { high: formatLength(range[1], units, digits), low: formatLength(range[0], units, digits) };
}

/** Draws the key in `rect` (`[left, top, right, bottom]`, canvas pixels): the caption above, the ramp in the middle,
 * an end label under each end. Text and outlines are in the canvas's current fill and stroke (the sheet's ink). Draws
 * nothing for no fill or a flat tint. */
export function drawKeyRamp(g: CanvasRenderingContext2D, rect: [number, number, number, number], _caption: string, key?: KeyRampInfo | null): void {
  if (!key || (key.mode !== 'depth' && key.mode !== 'height')) return;
  const mode = key.mode;
  const [l, t, r, b] = rect;
  const w = r - l;
  const h = b - t;
  if (w <= 0 || h <= 0) return;
  const pad = Math.min(w, h) * 0.12;
  const x0 = l + pad;
  const x1 = r - pad;
  const barTop = t + h * 0.4;
  const barH = h * 0.22;
  const step = (x1 - x0) / KEY_STEPS;
  const labels = keyLabels(key.range, key.units);
  g.save();
  g.textBaseline = 'alphabetic';
  g.font = `${h * 0.2}px system-ui, sans-serif`;
  g.textAlign = 'left';
  g.fillText(keyCaption(mode), x0, t + h * 0.3);
  for (let i = 0; i < KEY_STEPS; i++) {
    g.save();
    g.fillStyle = keyColor(mode, i, key.bw);
    g.fillRect(x0 + step * i, barTop, step + 0.5, barH);
    g.restore();
  }
  g.strokeRect(x0, barTop, x1 - x0, barH);
  g.font = `${h * 0.16}px system-ui, sans-serif`;
  const labelY = barTop + barH + h * 0.2;
  g.fillText(labels.high, x0, labelY);
  g.textAlign = 'right';
  g.fillText(labels.low, x1, labelY);
  g.restore();
}
