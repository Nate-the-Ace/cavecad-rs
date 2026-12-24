// How a type of linework looks on a 2D canvas. One place, so the Profile, Cross Section, sketchpad, Map and sheets draw a
// wall, a ledge or a pit the same way. The working views draw in the app theme's colours with the built-in weights; only
// sheets (preview, print, PDF) draw in the open cave's Map Style on its paper, through each thing's layer, with a line's own
// look on top.
import type { TypeStyle } from './engine';
import { NO_LAYER_LOOKS, layerIdOf, readLayerLooks, sheetBase, workingLook, type FrameLook, type LayerLooks, type WorkingLook } from './layer-looks';
import { frameLooks, type FrameOverrides } from './frame-layers';
import { parseStyle, patternName, drawing } from './line-style.svelte';
import { dashPx } from './dash';
import { parseItemLook, weightPx } from './item-look';
import { isDark } from './theme';
import { inkCss, type InkRole } from './ink-colors';

let palette = new Map<string, TypeStyle>();
let paper = '#ffffff';
let layerLooks: LayerLooks = NO_LAYER_LOOKS;
/** Where the device's Layer looks switch is read from (option `layerLooks`, off by default), installed by
 *  `cave.svelte.ts` (importing it here would close an import ring through the drawing code, as for Ink style). */
var readLayerLooksSwitch: (() => boolean) | undefined;

const listeners = new Set<() => void>();

const HEX = /^#[0-9a-f]{6}$/i;

/** Remembers the open cave's resolved palette and paper (call after the engine loads and after any style change). A
 *  missing or unreadable paper is white, never the last cave's. */
export function setInkPalette(styles: TypeStyle[], givenPaper?: string) {
  palette = new Map(styles.map((s) => [s.key, s]));
  paper = typeof givenPaper === 'string' && HEX.test(givenPaper.trim()) ? givenPaper.trim().toLowerCase() : '#ffffff';
  for (const f of listeners) f();
}

/** Remembers every layer's resolved look (the engine's `layer_looks()`, parsed), which sheets draw a thing on a layer of
 *  its own with (call with the palette: after the engine loads and after any style or layer change). */
export function setLayerLooks(json: unknown) {
  layerLooks = readLayerLooks(json);
  for (const f of listeners) f();
}

/** Installs where the Layer looks switch is read from (call once, from `cave.svelte.ts`). */
export function installLayerLooksSwitch(f: () => boolean) {
  readLayerLooksSwitch = f;
}

/** Whether the working views draw each thing in its layer's look now (the Layer looks switch) instead of the theme's
 *  look per kind. Sheets always draw through layers, whatever it says. */
export function layerLooksShown(): boolean {
  return readLayerLooksSwitch?.() ?? false;
}

/** A kind's look in the working views with the Layer looks switch on, for what is drawn by kind alone (the 3D survey
 *  lines: legs, splays, walls, all on their kinds' default layers); `undefined` while the switch is off or for a kind
 *  with no look, when the caller draws the theme's look as before. */
export function viewKindLook(kind: string): WorkingLook | undefined {
  return layerLooksShown() ? workingLook(kind, palette.get(kind), undefined, layerLooks, undefined, isDark(), themeText()) : undefined;
}

/** The theme's text colour now (`--text`): what near-black (or near-white) layer colours show as (colour 7). */
function themeText(): string {
  return typeof document === 'undefined' ? '' : getComputedStyle(document.documentElement).getPropertyValue('--text').trim();
}

/** The layer id a thing of kind `kind` is on (`layer`: the scene's, present for a layer of your own and for a thing on
 *  its profile or section default layer), for a viewframe's VP Show and VP look; `undefined` for a kind no layer lists. */
export function layerOf(kind: string, layer?: string): string | undefined {
  return layerIdOf(kind, layer, layerLooks);
}

/** `#rrggbb` with an alpha as a CSS colour (the hex itself when fully opaque). */
function withAlpha(hex: string, alpha = 1): string {
  if (alpha >= 1 || !HEX.test(hex)) return hex;
  const n = parseInt(hex.slice(1), 16);
  return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${Math.max(0, alpha)})`;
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
  /** Line width in pixels at pen weight 1 (on a sheet, already in the sheet's own pixels: `mm` at its paper size). */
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
  /** On a sheet given its paper scale: pixels in a paper millimetre, for sizing what is laid out on paper (hand ink,
   *  leaders). Absent in the working views, which size those from the ground scale as they always have. */
  sheetPxPerMm?: number;
  /** On a sheet, a words kind's type (Map Style, with the item's own font and italic on top). Absent in the working views. */
  words?: SheetWords;
  /** On a sheet, a line kind's tapered ends, paper millimetres (0 or absent: none). */
  taperMm?: number;
}

/** How a words kind's words are set on a sheet. */
export interface SheetWords {
  font: 'sans' | 'serif' | 'mono' | 'cond';
  italic: boolean;
  case: 'as' | 'upper' | 'small';
  /** Letter spacing, em. */
  spacing: number;
  /** Type size, points on paper. */
  sizePt: number;
}

const WORD_FONTS = ['sans', 'serif', 'mono', 'cond'] as const;

/** The look of a kind (`style` a line's linetype, `pxPerM` the ground scale where it is, `look` its own Map Style look,
 *  `layer` its layer as the scene gives it: a layer of its own, or the profile or section default layer of a thing drawn
 *  there; absent while it is on its kind's plan default layer). */
export type LookFn = ((kind: string, style?: string, pxPerM?: number, look?: string, layer?: string) => Look) & {
  /** On a sheet: the same looks through viewframe `f`'s VP looks (its layer overrides). */
  inFrame?: (f: FrameOverrides) => LookFn;
};

/** A kind's built-in screen weight (pixels), opacity and pattern (mm), which a cave's Map Style never changes: the
 *  working views draw with these. Falls back to the resolved values for an engine that does not send `base` yet. */
export function screenStyle(st: TypeStyle): { weight: number; opacity: number; pattern: number[] } {
  return st.base ?? { weight: st.weight, opacity: st.opacity, pattern: st.pattern };
}

/**
 * A function that gives the look of any kind. The pattern is on paper, so its pixels come from `pxPerM` (how many pixels one
 * metre of ground is where the line is) and the drawing's scale; `paperPx` says instead how many pixels a paper millimetre
 * is (a printed sheet).
 *
 * `onWhite` (a sheet: the Sheets preview, printing and PDF) draws in the cave's Map Style through layers: the look of the
 * thing's layer (a layer of its own's look, else its kind's resolved palette entry), then `frame`'s override for that
 * layer (a viewframe's VP look, by layer id: `inFrame`), then the line's own look (`look`, see item-look.ts) on top
 * (`sheetBase` in layer-looks.ts). Otherwise (the working views:
 * Map, Profile, Cross Section, sketchpad) it draws as the app always has: the kind's ink role in the theme now in force,
 * its built-in weight and opacity (`screenStyle`), and no item look; Map Style changes nothing there. With the device's
 * Layer looks switch on (`layerLooksShown`), they draw each thing in its layer's look with its own look on top
 * (`workingLook`: colour 7 for the theme; no masks, words or tapers, which stay on sheets).
 */
export function looks(paperPx?: { pxPerMm: number }, onWhite = false, frame?: Map<string, FrameLook>): LookFn {
  const perMmAt = (pxPerM?: number) => (paperPx ? paperPx.pxPerMm : pxPerM !== undefined ? (pxPerM * drawing.scale) / 1000 : 0);
  if (!onWhite) {
    const css = getComputedStyle(document.documentElement);
    const v = (n: string) => css.getPropertyValue(n).trim();
    const theme = { text: v('--text'), muted: v('--muted'), accent: v('--accent'), warn: v('--warn'), danger: v('--danger') };
    const dark = isDark();
    const ink = (role: InkRole) => inkCss(role, dark, theme);
    const byLayer = layerLooksShown();
    // the layer look of each kind, layer and own look, worked out once per drawing (many lines share one)
    const layered = new Map<string, WorkingLook | undefined>();
    return (kind, style, pxPerM, look, layer) => {
      const st = palette.get(kind);
      // the Layer looks switch: each thing's layer look (and its own look), colour 7 for the theme; else the theme's
      let lay: WorkingLook | undefined;
      if (byLayer) {
        const key = `${kind}|${layer ?? ''}|${look ?? ''}`;
        if (layered.has(key)) lay = layered.get(key);
        else layered.set(key, (lay = workingLook(kind, st, layer, layerLooks, look, dark, theme.text)));
      }
      const scr = lay ? { weight: lay.weight, opacity: lay.opacity, pattern: lay.pattern } : st ? screenStyle(st) : null;
      const own = style ? parseStyle(style) : null;
      const pattern = own?.lt ? (drawing.patterns[own.lt] ?? []) : (scr?.pattern ?? []);
      const perMm = perMmAt(pxPerM);
      const weight = scr?.weight ?? 1.8;
      const base = { color: lay ? lay.color : ink(st ? st.ink : 'text'), weight, mm: lay ? lay.mm : weight / 6, alpha: scr?.opacity ?? 1, mask: false, maskScale: 1.1 };
      const custom = patternName(own?.lt);
      if (custom) return { ...base, dash: [], custom, pxPerMm: perMm * (own?.scale ?? 1) };
      return { ...base, dash: dashPx(pattern, perMm, own?.scale ?? 1, drawing.dotMm) };
    };
  }
  const fn: LookFn = (kind, style, pxPerM, look, layer) => {
    const st = sheetBase(kind, palette.get(kind), layer, layerLooks, frame);
    const own = style ? parseStyle(style) : null;
    const item = parseItemLook(look);
    // this line's own pattern, if it has one, else its type's; its scale lengthens or shortens both dash and gap
    const pattern = own?.lt ? (drawing.patterns[own.lt] ?? []) : (st?.pattern ?? []);
    const perMm = perMmAt(pxPerM);
    const dash = dashPx(pattern, perMm, own?.scale ?? 1, drawing.dotMm);
    const mm = item.mm ?? st?.mm ?? 0.3;
    const base = {
      color: item.color ?? st?.color ?? '#111111',
      mm,
      weight: weightPx(mm, perMm), // the paper weight at its true size where a paper mm is `perMm` pixels (a sheet gives it)
      alpha: item.opacity ?? st?.opacity ?? 1,
      mask: item.mask ?? st?.mask ?? false,
      maskScale: item.maskScale ?? st?.maskScale ?? 1.1,
      ...(paperPx ? { sheetPxPerMm: paperPx.pxPerMm } : {}),
      ...(st?.words
        ? {
            words: {
              font: (WORD_FONTS as readonly string[]).includes(item.font ?? '') ? (item.font as SheetWords['font']) : (WORD_FONTS as readonly string[]).includes(st.font) ? st.font : 'sans',
              italic: item.italic ?? !!st.italic,
              case: (st.case === 'upper' || st.case === 'small' ? st.case : 'as') as SheetWords['case'],
              spacing: Number.isFinite(st.spacing) ? Math.min(1, Math.max(0, st.spacing)) : 0,
              sizePt: Number.isFinite(st.sizePt) && st.sizePt > 0 ? st.sizePt : 9,
            },
          }
        : {}),
      ...(st?.line && Number.isFinite(st.taperMm) && st.taperMm > 0 ? { taperMm: st.taperMm } : {}),
    };
    const custom = patternName(own?.lt);
    if (custom) return { ...base, dash: [], custom, pxPerMm: perMm * (own?.scale ?? 1) };
    return { ...base, dash };
  };
  fn.inFrame = (f) => looks(paperPx, true, frameLooks(f, (lt) => drawing.patterns[lt]));
  return fn;
}
