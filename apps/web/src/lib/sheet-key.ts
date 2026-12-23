// The sheet's key to the passage fill: a ramp of ten steps with a label at each end and a caption above, drawn in
// the box the engine packed for it (a `keyramp` furniture shape). For now the ramp is a neutral grey from pale (high)
// to dark (low); the fill mode's own colours and the cave's floor range come later, here, without touching
// sheet-draw.ts.

/** How many steps the ramp has. */
export const KEY_STEPS = 10;

/** The grey of step `i` of `n`: pale at the high end, dark at the low end. */
export function keyGrey(i: number, n = KEY_STEPS): string {
  const t = n <= 1 ? 0 : i / (n - 1);
  const v = Math.round(235 - t * (235 - 70));
  return `rgb(${v}, ${v}, ${v})`;
}

/** Draws the key in `rect` (`[left, top, right, bottom]`, canvas pixels): `caption` above, the ramp in the middle,
 * an end label under each end. Text and outlines are in the canvas's current fill and stroke (the sheet's ink). */
export function drawKeyRamp(g: CanvasRenderingContext2D, rect: [number, number, number, number], caption: string): void {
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
  g.save();
  g.textBaseline = 'alphabetic';
  g.font = `${h * 0.2}px system-ui, sans-serif`;
  g.textAlign = 'left';
  g.fillText(caption, x0, t + h * 0.3);
  for (let i = 0; i < KEY_STEPS; i++) {
    g.save();
    g.fillStyle = keyGrey(i);
    g.fillRect(x0 + step * i, barTop, step + 0.5, barH);
    g.restore();
  }
  g.strokeRect(x0, barTop, x1 - x0, barH);
  g.font = `${h * 0.16}px system-ui, sans-serif`;
  const labelY = barTop + barH + h * 0.2;
  g.fillText('HIGH', x0, labelY);
  g.textAlign = 'right';
  g.fillText('LOW', x1, labelY);
  g.restore();
}
