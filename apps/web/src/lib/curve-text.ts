// Text along a curve (spec 2026-12-23-sheet-words-ink-design W1): where each letter of a passage name sits on its
// drawn curve. Pure: the caller measures letters and draws them. The words are centred on the curve, read left to
// right whichever way the curve was drawn (a curve that runs right to left overall is walked backwards), spread along
// the passage (a short name has its letters spaced out to span most of the curve, as a map names a passage; the Spacing
// setting is the least gap), and a name longer than its curve overruns evenly past both ends along the end directions
// rather than shrinking.

import { FONT_FAMILY, fontShorthand } from './font-families.ts';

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

/** The letters of `text` as drawn: NFC-normalised, a letter and its combining marks kept together (grapheme clusters
 *  where the platform has `Intl.Segmenter`, else code points). */
export function graphemes(text: string): string[] {
  const t = text.normalize('NFC');
  const Seg = (Intl as unknown as { Segmenter?: new (l?: string, o?: { granularity: string }) => { segment(s: string): Iterable<{ segment: string }> } }).Segmenter;
  if (Seg) return Array.from(new Seg(undefined, { granularity: 'grapheme' }).segment(t), (p) => p.segment);
  return Array.from(t);
}

/** Whether a curve from `a` to `b` is walked backwards so its words stay upright: it runs right to left overall, or it
 *  runs straight up or down (within 1% of its height) and is drawn downwards (canvas y down), so every vertical name
 *  reads bottom to top. */
export function readsBackwards(a: CurvePt, b: CurvePt): boolean {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  return Math.abs(dx) <= Math.abs(dy) * 0.01 ? dy > 0 : dx < 0;
}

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
  const chars = graphemes(text);
  if (!chars.length) return [];
  // Drop repeated points so every segment has a direction.
  const raw: CurvePt[] = [];
  for (const p of pts) {
    if (!Number.isFinite(p.x) || !Number.isFinite(p.y)) continue;
    const q = raw[raw.length - 1];
    if (!q || Math.hypot(p.x - q.x, p.y - q.y) > 1e-9) raw.push({ x: p.x, y: p.y });
  }
  if (raw.length < 2) return [];
  const path = readsBackwards(raw[0], raw[raw.length - 1]) ? raw.slice().reverse() : raw;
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

/** The CSS stacks of the four type families (spec W2), one map shared with the notes' words (lib/font-families.ts). */
export const WORD_FAMILY: Record<string, string> = FONT_FAMILY;

/** How a passage name's words are set: the family stack, italic, size in pixels, colour, case and letter spacing (em). */
export interface CurveWordsLook {
  family: string;
  italic: boolean;
  sizePx: number;
  color: string;
  case: 'as' | 'upper' | 'small';
  spacing: number;
}

/** The canvas font for a passage name's words of `px` pixels: small capitals are part of the shorthand. */
export function curveWordsFont(look: Pick<CurveWordsLook, 'family' | 'italic' | 'case'>, px: number): string {
  return fontShorthand(px, look.family, { italic: look.italic, smallCaps: look.case === 'small' });
}

/** Draws `text` along the canvas polyline `pts` (see `layoutCurveText`) in `look`, filled in the context's alpha. */
export function drawCurveWords(g: CanvasRenderingContext2D, pts: readonly CurvePt[], text: string, look: CurveWordsLook): void {
  if (!text.trim() || !(look.sizePx > 0.5) || pts.length < 2) return;
  const t = look.case === 'upper' ? text.toUpperCase() : text;
  g.save();
  const font = curveWordsFont(look, look.sizePx);
  g.font = font;
  const measure = (ch: string) => g.measureText(ch).width;
  const glyphs = layoutCurveText(pts, t, measure, look.spacing * look.sizePx);
  g.fillStyle = look.color;
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  for (const q of glyphs) {
    if (!q.ch.trim()) continue;
    g.save();
    g.translate(q.x, q.y);
    g.rotate(q.angle);
    g.font = font;
    g.fillText(q.ch, 0, 0);
    g.restore();
  }
  g.restore();
}
