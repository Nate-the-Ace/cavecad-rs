// The microphone mark the Map draws beside a station that has voice notes (Map menu > Survey > Notes hides them), with
// the count when there is more than one: where it sits from the station (where a camera mark would, or right of the
// camera mark and its count when the station has photos), whether a click is on it, and the drawing. Pixel maths only.

/** The mark's colour (the mockup's purple, apart from the camera mark's accent). */
export const VOICE_COLOR = '#7a3fd0';
/** How far up from its station the mark sits, in screen pixels (level with the camera mark). */
export const VOICE_MARK_DY = -12;
/** How near (pixels) a click must be to the mark's middle. */
export const VOICE_MARK_HIT = 8;

/** How far right of its station the mark sits: right of the camera mark and its count when the station has photos. */
export function voiceMarkDx(hasPhotos: boolean): number {
  return hasPhotos ? 40 : 12;
}

/** True when the screen point (x, y) is on the mark of a station drawn at (sx, sy). */
export function onVoiceMark(x: number, y: number, sx: number, sy: number, hasPhotos: boolean): boolean {
  return Math.hypot(x - (sx + voiceMarkDx(hasPhotos)), y - (sy + VOICE_MARK_DY)) <= VOICE_MARK_HIT;
}

/** A small microphone in a circle centred at (x, y), in the current stroke (and the fill behind it), with `count` beside it when over one. */
export function drawMicMark(g: CanvasRenderingContext2D, x: number, y: number, count: number): void {
  g.beginPath();
  g.arc(x, y, 6.5, 0, Math.PI * 2);
  g.fill();
  g.stroke();
  const fill = g.fillStyle;
  g.fillStyle = g.strokeStyle;
  g.beginPath();
  g.roundRect(x - 1.5, y - 3.5, 3, 5, 1.5);
  g.fill();
  g.beginPath();
  g.arc(x, y, 2.6, 0, Math.PI);
  g.stroke();
  if (count > 1) {
    g.font = '9px system-ui, sans-serif';
    g.fillText(String(count), x + 9, y + 3);
  }
  g.fillStyle = fill;
}
