// Text along a curve (spec 2026-12-23-sheet-words-ink-design W1): where each letter of a passage name sits on its
// drawn curve. Pure: the caller measures letters and draws them. The words are centred on the curve, read left to
// right whichever way the curve was drawn (a curve that runs right to left overall is walked backwards), spread by
// the spacing, and a name longer than its curve overruns evenly past both ends along the end directions rather than
// shrinking.

export interface CurvePt {
  x: number;
  y: number;
}

/** One letter: its centre on the curve, the curve's direction there (radians, canvas y down) and the letter. */
export interface CurveGlyph {
  x: number;
  y: number;
  angle: number;
  ch: string;
}

/** Glyph centres along `pts` (pixels) for `text`; `measure` gives a letter's advance width in pixels and `spacing`
 *  is the extra gap between letters in pixels. Returns [] for empty text or a curve with no length. */
export function layoutCurveText(
  pts: readonly CurvePt[],
  text: string,
  measure: (ch: string) => number,
  spacing = 0,
): CurveGlyph[] {
  const chars = Array.from(text);
  if (!chars.length) return [];
  // Drop repeated points so every segment has a direction.
  const raw: CurvePt[] = [];
  for (const p of pts) {
    if (!Number.isFinite(p.x) || !Number.isFinite(p.y)) continue;
    const q = raw[raw.length - 1];
    if (!q || Math.hypot(p.x - q.x, p.y - q.y) > 1e-9) raw.push({ x: p.x, y: p.y });
  }
  if (raw.length < 2) return [];
  const path = raw[raw.length - 1].x < raw[0].x ? raw.slice().reverse() : raw;
  const cum = [0];
  for (let i = 1; i < path.length; i++) cum.push(cum[i - 1] + Math.hypot(path[i].x - path[i - 1].x, path[i].y - path[i - 1].y));
  const total = cum[cum.length - 1];
  const widths = chars.map((c) => Math.max(0, measure(c) || 0));
  const width = widths.reduce((a, b) => a + b, 0) + spacing * (chars.length - 1);

  const at = (s: number): { x: number; y: number; angle: number } => {
    // Find the segment holding arc length s; before the start or past the end, run on along the end segment.
    let i = 1;
    if (s >= total) i = path.length - 1;
    else if (s > 0) while (i < path.length - 1 && cum[i] < s) i++;
    const a = path[i - 1];
    const b = path[i];
    const len = cum[i] - cum[i - 1];
    const t = (s - cum[i - 1]) / len;
    return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, angle: Math.atan2(b.y - a.y, b.x - a.x) };
  };

  const out: CurveGlyph[] = [];
  let s = (total - width) / 2;
  for (let k = 0; k < chars.length; k++) {
    const p = at(s + widths[k] / 2);
    out.push({ x: p.x, y: p.y, angle: p.angle, ch: chars[k] });
    s += widths[k] + spacing;
  }
  return out;
}
