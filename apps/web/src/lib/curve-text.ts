// Text along a curve (spec 2026-12-23-sheet-words-ink-design W1): where each letter of a passage name sits on its
// drawn curve. Pure: the caller measures letters and draws them. The words are centred on the curve, read left to
// right whichever way the curve was drawn (a curve that runs right to left overall is walked backwards), spread along
// the passage (a short name has its letters spaced out to span most of the curve, as a map names a passage; the Spacing
// setting is the least gap), and a name longer than its curve overruns evenly past both ends along the end directions
// rather than shrinking.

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

/** How much of the curve a short name spans once spread out. */
export const CURVE_FILL = 0.9;

/** Glyph centres along `pts` (pixels) for `text`; `measure` gives a letter's advance width in pixels and `spacing`
 *  is the least extra gap between letters in pixels. A name shorter than `fill` of the curve has its gaps widened to span
 *  that much (0: no spreading). Returns [] for empty text or a curve with no length. */
export function layoutCurveText(
  pts: readonly CurvePt[],
  text: string,
  measure: (ch: string) => number,
  spacing = 0,
  fill = CURVE_FILL,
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
  const letters = widths.reduce((a, b) => a + b, 0);
  // spread a short name along the passage: the gaps grow until it spans `fill` of the curve (never below `spacing`)
  if (chars.length > 1 && fill > 0) spacing = Math.max(spacing, (total * fill - letters) / (chars.length - 1));
  const width = letters + spacing * (chars.length - 1);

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

/** The CSS stacks of the four type families (spec W2): families every computer has, no font files. */
export const WORD_FAMILY: Record<string, string> = {
  sans: 'system-ui, sans-serif',
  serif: "Georgia, 'Times New Roman', serif",
  mono: 'ui-monospace, Menlo, Consolas, monospace',
  cond: "'Arial Narrow', 'Helvetica Neue Condensed', sans-serif-condensed, sans-serif",
};

/** How a passage name's words are set: the family stack, italic, size in pixels, colour, case and letter spacing (em). */
export interface CurveWordsLook {
  family: string;
  italic: boolean;
  sizePx: number;
  color: string;
  case: 'as' | 'upper' | 'small';
  spacing: number;
}

/** True when the canvas draws real small capitals (`fontVariantCaps`); otherwise they are made from capitals. */
export function hasSmallCaps(g: CanvasRenderingContext2D): boolean {
  return 'fontVariantCaps' in g;
}

/**
 * Draws `text` along the canvas polyline `pts` (see `layoutCurveText`) in `look`, filled in the context's alpha. Small
 * capitals use the canvas's own where it has them, else a lowercase letter is drawn as a capital at 80% size.
 */
export function drawCurveWords(g: CanvasRenderingContext2D, pts: readonly CurvePt[], text: string, look: CurveWordsLook): void {
  if (!text.trim() || !(look.sizePx > 0.5) || pts.length < 2) return;
  const t = look.case === 'upper' ? text.toUpperCase() : text;
  g.save();
  const real = look.case === 'small' && hasSmallCaps(g);
  const fake = look.case === 'small' && !real;
  if (real) (g as CanvasRenderingContext2D & { fontVariantCaps: string }).fontVariantCaps = 'small-caps';
  const font = (px: number) => `${look.italic ? 'italic ' : ''}${px}px ${look.family}`;
  const small = (ch: string) => fake && ch !== ch.toUpperCase();
  const fontFor = (ch: string) => font(small(ch) ? look.sizePx * 0.8 : look.sizePx);
  const glyph = (ch: string) => (fake ? ch.toUpperCase() : ch);
  const measure = (ch: string) => {
    g.font = fontFor(ch);
    return g.measureText(glyph(ch)).width;
  };
  const glyphs = layoutCurveText(pts, t, measure, look.spacing * look.sizePx);
  g.fillStyle = look.color;
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  for (const q of glyphs) {
    if (!q.ch.trim()) continue;
    g.save();
    g.translate(q.x, q.y);
    g.rotate(q.angle);
    g.font = fontFor(q.ch);
    g.fillText(glyph(q.ch), 0, 0);
    g.restore();
  }
  g.restore();
}
