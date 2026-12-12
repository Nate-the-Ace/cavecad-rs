// The camera mark the Map draws beside a station that has photos (Map menu > Survey > Photos hides them), with the count
// when there is more than one, and the dashed line of the selected photo's direction: where the mark sits from the
// station, whether a click is on it, the line's screen segment, and the drawing. Pixel maths only.

/** Where the mark sits from its station, in screen pixels: up and to the right, clear of the station marker. */
export const PHOTO_MARK_DX = 12;
export const PHOTO_MARK_DY = -12;
/** How near (pixels) a click must be to the mark's middle. */
export const PHOTO_MARK_HIT = 9;
/** How long the selected photo's direction line is, in screen pixels. */
export const PHOTO_AIM_PX = 40;

/** True when the screen point (x, y) is on the mark of a station drawn at (sx, sy). */
export function onPhotoMark(x: number, y: number, sx: number, sy: number): boolean {
  return Math.hypot(x - (sx + PHOTO_MARK_DX), y - (sy + PHOTO_MARK_DY)) <= PHOTO_MARK_HIT;
}

/**
 * The direction line on screen: from the station `p0` toward `p1` (the station plus one metre along the bearing, both
 * projected), `len` pixels long. Null when the two project onto one point (the bearing points at the viewer).
 */
export function aimSegment(p0: [number, number], p1: [number, number], len: number): [number, number, number, number] | null {
  const dx = p1[0] - p0[0];
  const dy = p1[1] - p0[1];
  const d = Math.hypot(dx, dy);
  if (d < 1e-6) return null;
  return [p0[0], p0[1], p0[0] + (dx / d) * len, p0[1] + (dy / d) * len];
}

/** A small camera (body and lens) centred at (x, y) in the current stroke and fill, with `count` beside it when over one. */
export function drawCameraMark(g: CanvasRenderingContext2D, x: number, y: number, count: number): void {
  g.beginPath();
  g.roundRect(x - 9, y - 6.5, 18, 13, 3);
  g.fill();
  g.stroke();
  g.beginPath();
  g.arc(x, y, 3.2, 0, Math.PI * 2);
  g.stroke();
  if (count > 1) {
    const fill = g.fillStyle;
    g.fillStyle = g.strokeStyle;
    g.font = '9px system-ui, sans-serif';
    g.fillText(String(count), x + 12, y + 3);
    g.fillStyle = fill;
  }
}

/** Direction marks are one orange, apart from the survey's blue (screen and online maps only: never printed or exported). */
export const DIRECTION_INK = '#e8590c';

/**
 * A direction at (x, y): its line (`angle` radians counter-clockwise from screen right, `len` pixels), its field-of-view
 * cone (`half` radians either side), a clip's sweep as a light wedge (`wedge` [low, high] radians), and ⊙ (`toward`)
 * or ⊗ (`away`) at the point.
 */
export function drawViewDirection(g: CanvasRenderingContext2D, x: number, y: number, d: { angle: number; len: number; half: number | null; wedge: [number, number] | null; mark: 'toward' | 'away' | null }): void {
  g.save();
  g.strokeStyle = DIRECTION_INK;
  g.fillStyle = DIRECTION_INK;
  if (d.wedge) {
    g.globalAlpha = 0.12;
    g.beginPath();
    g.moveTo(x, y);
    g.arc(x, y, Math.max(d.len, 24) * 1.15, -d.wedge[1], -d.wedge[0]);
    g.closePath();
    g.fill();
  }
  if (d.half !== null && d.len > 2) {
    g.globalAlpha = 0.22;
    g.beginPath();
    g.moveTo(x, y);
    g.arc(x, y, d.len, -(d.angle + d.half), -(d.angle - d.half));
    g.closePath();
    g.fill();
  }
  g.globalAlpha = 1;
  g.lineWidth = 1.8;
  if (d.len > 2) {
    g.beginPath();
    g.moveTo(x, y);
    g.lineTo(x + d.len * Math.cos(d.angle), y - d.len * Math.sin(d.angle));
    g.stroke();
  }
  if (d.mark) {
    const r = 5.5;
    g.beginPath();
    g.arc(x, y, r + 2.5, 0, Math.PI * 2);
    g.stroke();
    g.beginPath();
    if (d.mark === 'toward') {
      g.arc(x, y, 1.8, 0, Math.PI * 2);
      g.fill();
    } else {
      g.moveTo(x - r * 0.7, y - r * 0.7);
      g.lineTo(x + r * 0.7, y + r * 0.7);
      g.moveTo(x + r * 0.7, y - r * 0.7);
      g.lineTo(x - r * 0.7, y + r * 0.7);
      g.stroke();
    }
  }
  g.restore();
}
