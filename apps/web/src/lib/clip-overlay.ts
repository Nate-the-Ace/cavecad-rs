// Draws a clip's direction over a picture of it: a compass strip along the top (true heading, centred, labels from
// clip-track.ts `stripLabels`) and a tilt bar along the right edge. The live overlay (ClipOverlay.svelte) and the shared
// copy with direction drawn in (clip-burn.ts) both draw with this, so they look the same.
import { stripLabels } from './clip-track';

/** Text that reads over anything (the picture, the depth tint): white with a dark edge. */
function label(g: CanvasRenderingContext2D, text: string, x: number, y: number, u: number): void {
  g.save();
  g.lineJoin = 'round';
  g.lineWidth = 3 * u;
  g.strokeStyle = 'rgba(0, 0, 0, 0.85)';
  g.strokeText(text, x, y);
  g.fillStyle = '#fff';
  g.fillText(text, x, y);
  g.restore();
}

/** Draws the overlay for `heading` (true, or null) and `tilt` (or null) onto a w×h canvas. */
export function drawDirection(g: CanvasRenderingContext2D, w: number, h: number, heading: number | null, tilt: number | null): void {
  const u = Math.max(1, Math.min(w, h) / 360); // scale with the picture
  g.save();
  g.font = `${Math.round(12 * u)}px system-ui, sans-serif`;
  g.textAlign = 'center';
  g.lineWidth = 1.5 * u;
  if (heading !== null) {
    const stripH = 34 * u;
    const span = 120;
    const pxPerDeg = (w * 0.8) / span;
    g.fillStyle = 'rgba(0, 0, 0, 0.45)';
    g.fillRect(w * 0.1, 8 * u, w * 0.8, stripH);
    g.strokeStyle = '#fff';
    g.fillStyle = '#fff';
    for (const l of stripLabels(heading, span)) {
      const x = w / 2 + l.offset * pxPerDeg;
      g.beginPath();
      g.moveTo(x, 8 * u + stripH - (l.label ? 10 : 6) * u);
      g.lineTo(x, 8 * u + stripH);
      g.stroke();
      if (l.label) g.fillText(l.label, x, 8 * u + 14 * u);
    }
    g.fillStyle = '#ffd24a';
    g.beginPath(); // the centre mark
    g.moveTo(w / 2, 8 * u + stripH + 6 * u);
    g.lineTo(w / 2 - 6 * u, 8 * u + stripH + 14 * u);
    g.lineTo(w / 2 + 6 * u, 8 * u + stripH + 14 * u);
    g.fill();
    label(g, `${Math.round(heading)}° true`, w / 2, 8 * u + stripH + 28 * u, u);
  }
  if (tilt !== null) {
    const barH = h * 0.5;
    const x = w - 22 * u;
    const y0 = h / 2 - barH / 2;
    g.fillStyle = 'rgba(0, 0, 0, 0.45)';
    g.fillRect(x - 8 * u, y0, 16 * u, barH);
    g.strokeStyle = 'rgba(255, 255, 255, 0.6)';
    g.beginPath(); // level
    g.moveTo(x - 8 * u, h / 2);
    g.lineTo(x + 8 * u, h / 2);
    g.stroke();
    const y = h / 2 - (Math.max(-90, Math.min(90, tilt)) / 90) * (barH / 2);
    g.fillStyle = '#ffd24a';
    g.fillRect(x - 8 * u, y - 2 * u, 16 * u, 4 * u);
    g.textAlign = 'right';
    label(g, `${tilt > 0 ? '+' : tilt < 0 ? '−' : ''}${Math.abs(Math.round(tilt))}°`, x - 12 * u, y + 4 * u, u);
  }
  g.restore();
}
