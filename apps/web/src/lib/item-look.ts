// A drawn line's own look (Map Style per-item override) as the engine sends it:
// `#rrggbb;mm;opacity;mask;maskscale;font;italic`, each part empty when the line follows its kind (By Kind). Engine-free so
// it can be checked on its own.

export interface ItemLook {
  color: string | null;
  mm: number | null;
  opacity: number | null;
  /** Background mask: true on, false off, null By Kind. */
  mask: boolean | null;
  /** How big the mask is against the thing's own extent, held to 1–3; null By Kind. */
  maskScale: number | null;
  /** A word's own type family on sheets (`sans`, `serif`, `mono`, `cond`); null By Kind. */
  font: string | null;
  /** A word's own italic on sheets: true italic, false upright, null By Kind. */
  italic: boolean | null;
}

/** The type families a word may take (cave_style::Font). */
export const FONTS = ['sans', 'serif', 'mono', 'cond'] as const;

/** The ranges the engine holds a look's numbers to (cave-style `WEIGHT_RANGE_MM`, `MASK_SCALE_RANGE`). */
const WEIGHT_RANGE_MM: [number, number] = [0.05, 3];
const MASK_SCALE_RANGE: [number, number] = [1, 3];

const HEX = /^#[0-9a-f]{6}$/i;

/** Reads a line's own look; anything unreadable is By Kind. */
export function parseItemLook(text: string | undefined): ItemLook {
  const [c = '', w = '', o = '', m = '', s = '', f = '', i = ''] = (typeof text === 'string' ? text : '').split(';');
  const num = (t: string) => (t.trim() === '' || !Number.isFinite(Number(t)) ? null : Number(t));
  const held = (t: string, [lo, hi]: [number, number]) => {
    const n = num(t);
    return n === null ? null : Math.min(hi, Math.max(lo, n));
  };
  const mask = m.trim();
  const font = f.trim();
  const italic = i.trim();
  return {
    color: HEX.test(c.trim()) ? c.trim().toLowerCase() : null,
    mm: held(w, WEIGHT_RANGE_MM),
    opacity: held(o, [0, 1]),
    mask: mask === '1' ? true : mask === '0' ? false : null,
    maskScale: held(s, MASK_SCALE_RANGE),
    font: (FONTS as readonly string[]).includes(font) ? font : null,
    italic: italic === '1' ? true : italic === '0' ? false : null,
  };
}

/** The thinnest line drawn, pixels: anything thinner disappears on screen. */
export const HAIRLINE_PX = 0.75;
/** The old palette's screen pixels per paper mm (cave_style::PX_PER_MM), used when no paper scale is known. */
export const PX_PER_MM = 6;

/** Pixels for a paper weight of `mm` where a paper millimetre is `pxPerMm` pixels (0 when unknown); always a finite width
 *  no thinner than a hairline, whatever comes in. */
export function weightPx(mm: number, pxPerMm: number): number {
  const px = pxPerMm > 0 && Number.isFinite(pxPerMm) ? mm * pxPerMm : mm * PX_PER_MM;
  return Number.isFinite(px) ? Math.max(HAIRLINE_PX, px) : HAIRLINE_PX;
}
