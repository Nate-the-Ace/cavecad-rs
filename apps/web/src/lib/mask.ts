// Background masks (Map Style, sheets only): a paper-coloured box round a symbol's or word's own extent, painted after
// the lines and before the symbols and words, so the lines beneath break round it. Engine-free.

/** A box in pixels: `x`, `y` its top-left corner before any turn, `angle` (radians) a turn about its centre. */
export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
  angle?: number;
}

/** `b` scaled about its centre by `scale` (1 its own border, 1.1 ten percent larger each way). */
export function maskBox(b: Box, scale: number): Box {
  const s = Math.max(1, Number.isFinite(scale) ? scale : 1);
  const w = b.w * s;
  const h = b.h * s;
  return { ...b, x: b.x + (b.w - w) / 2, y: b.y + (b.h - h) / 2, w, h };
}

/** Paints the masks (`boxes`, in pixels) in `paper`. */
export function paintMasks(g: CanvasRenderingContext2D, boxes: Box[], paper: string) {
  if (boxes.length === 0) return;
  g.save();
  g.globalAlpha = 1;
  g.setLineDash([]);
  g.fillStyle = paper;
  for (const b of boxes) {
    if (b.angle) {
      g.save();
      g.translate(b.x + b.w / 2, b.y + b.h / 2);
      g.rotate(b.angle);
      g.fillRect(-b.w / 2, -b.h / 2, b.w, b.h);
      g.restore();
    } else g.fillRect(b.x, b.y, b.w, b.h);
  }
  g.restore();
}
