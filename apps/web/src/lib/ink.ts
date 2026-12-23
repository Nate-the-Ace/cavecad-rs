// How a type of linework looks on a 2D canvas: the colour, weight, linetype and opacity the open cave's Map Style
// resolves for its kind, with a line's own look on top. One place, so the Profile, Cross Section, sketchpad, Map and
// sheets draw a wall, a ledge or a pit the same way, in the cave's own colours on its own paper, whatever the app theme.
import type { TypeStyle } from './engine';
import { parseStyle, patternName, drawing } from './line-style.svelte';
import { dashPx } from './dash';
import { parseItemLook } from './item-look';

let palette = new Map<string, TypeStyle>();
let paper = '#ffffff';

const listeners = new Set<() => void>();

const HEX = /^#[0-9a-f]{6}$/i;

/** Remembers the open cave's resolved palette and paper (call after the engine loads and after any style change). A
 *  missing or unreadable paper is white, never the last cave's. */
export function setInkPalette(styles: TypeStyle[], paperColor?: string) {
  palette = new Map(styles.map((s) => [s.key, s]));
  paper = typeof paperColor === 'string' && HEX.test(paperColor.trim()) ? paperColor.trim().toLowerCase() : '#ffffff';
  for (const f of listeners) f();
}

/** `#rrggbb` with an alpha as a CSS colour (the hex itself when fully opaque). */
export function withAlpha(hex: string, alpha = 1): string {
  if (alpha >= 1 || !HEX.test(hex)) return hex;
  const n = parseInt(hex.slice(1), 16);
  return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${Math.max(0, alpha)})`;
}

/** `a` moved `t` of the way toward `b` (both `#rrggbb`). */
export function mixHex(a: string, b: string, t: number): string {
  if (!HEX.test(a) || !HEX.test(b)) return a;
  const x = parseInt(a.slice(1), 16);
  const y = parseInt(b.slice(1), 16);
  const ch = (s: number) => Math.round(((x >> s) & 255) * (1 - t) + ((y >> s) & 255) * t);
  return `#${((ch(16) << 16) | (ch(8) << 8) | ch(0)).toString(16).padStart(6, '0')}`;
}

/** The colour the open cave's Map Style gives a kind (with `alpha` times the kind's opacity); a colour that reads on the
 *  paper when the kind is not in the palette. */
export function kindInk(kind: string, alpha = 1): string {
  const st = palette.get(kind);
  return st ? withAlpha(st.color, alpha * st.opacity) : paperInk(alpha);
}

/** The open cave's paper colour, `#rrggbb`. */
export function paperColor(): string {
  return paper;
}

/** A colour that reads on the paper (near black on light paper, near white on dark), for grids, scale bars and other
 *  marks drawn over it that are not a kind of their own; `alpha` below 1 gives an rgba. */
export function paperInk(alpha = 1): string {
  const n = parseInt(paper.slice(1), 16);
  const lum = (0.2126 * ((n >> 16) & 255) + 0.7152 * ((n >> 8) & 255) + 0.0722 * (n & 255)) / 255;
  return withAlpha(lum > 0.5 ? '#111111' : '#f0f0f0', alpha);
}

/** Calls `f` whenever the palette or paper changes; returns the unsubscribe. */
export function onInk(f: () => void): () => void {
  listeners.add(f);
  return () => listeners.delete(f);
}

/** How to stroke one kind of line on a canvas right now. */
export interface Look {
  color: string;
  /** Line width in pixels at pen weight 1. */
  weight: number;
  /** Line weight on paper, millimetres. */
  mm: number;
  dash: number[];
  alpha: number;
  /** Draw a paper-coloured mask behind it (symbols and words). */
  mask: boolean;
  /** How big the mask is against the thing's own extent (1 its border, 1.1 ten percent larger). */
  maskScale: number;
  /** The name of the caver's own linetype this line is drawn with, if any: its marks replace the dashes. */
  custom?: string;
  /** Pixels in a paper millimetre where this line is (with the line's own scale), for laying a custom linetype out. */
  pxPerMm?: number;
}

/** The look of a kind (`style` a line's linetype, `pxPerM` the ground scale where it is, `look` its own Map Style look). */
export type LookFn = (kind: string, style?: string, pxPerM?: number, look?: string) => Look;

/**
 * A function that gives the look of any kind in the cave's Map Style, then the line's own look (`look`, see item-look.ts)
 * on top. The pattern is on paper, so its pixels come from `pxPerM` (how many pixels one metre of ground is where the line
 * is) and the drawing's scale; `paperPx` says instead how many pixels a paper millimetre is (a printed sheet). `onWhite` is
 * kept for callers and no longer changes colours: the map is always drawn in the cave's own colours on its own paper.
 */
export function looks(paperPx?: { pxPerMm: number }, _onWhite = false): LookFn {
  return (kind, style, pxPerM, look) => {
    const st = palette.get(kind);
    const own = style ? parseStyle(style) : null;
    const item = parseItemLook(look);
    // this line's own pattern, if it has one, else its type's; its scale lengthens or shortens both dash and gap
    const pattern = own?.lt ? (drawing.patterns[own.lt] ?? []) : (st?.pattern ?? []);
    const perMm = paperPx ? paperPx.pxPerMm : pxPerM !== undefined ? (pxPerM * drawing.scale) / 1000 : 0;
    const dash = dashPx(pattern, perMm, own?.scale ?? 1, drawing.dotMm);
    const mm = item.mm ?? st?.mm ?? 0.3;
    const base = {
      color: item.color ?? st?.color ?? '#111111',
      mm,
      weight: mm * 6, // the old screen pixels per paper mm (cave_style::PX_PER_MM); Task 6 turns this into true paper size
      alpha: item.opacity ?? st?.opacity ?? 1,
      mask: item.mask ?? st?.mask ?? false,
      maskScale: item.maskScale ?? st?.maskScale ?? 1.1,
    };
    const custom = patternName(own?.lt);
    if (custom) return { ...base, dash: [], custom, pxPerMm: perMm * (own?.scale ?? 1) };
    return { ...base, dash };
  };
}
