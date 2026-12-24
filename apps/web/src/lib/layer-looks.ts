// How a sheet resolves a drawn thing's look through its layer (spec 2026-12-23-layers-design, "Engine"): the thing's own
// look wins (laid on afterwards by ink.ts from its item look text), then a viewframe's override for its layer, then its
// layer's look. A thing on its kind's default layer starts from its kind's palette entry, exactly as before layers (a
// default layer's look is that entry; a point symbol keeps its own entry over its family's); a thing on a layer of its
// own starts from that layer's look (`layer_looks()` in the engine). A thing drawn in a profile or a cross section is on
// that view's default layer of its kind (Nathan, 2026-12-23: Plan, Profile and Section drawings are on separate layers):
// it starts from its kind's palette entry too. Every drawn default layer (Plan, Profile, Sections) lays only the parts
// set on it (`parts`) over that entry, so a look set on one view's layer never reaches the others (Nathan: "Sections,
// Profiles and Plan linework need to be separate"). Engine-free so it can be checked on its own.
import type { TypeStyle } from './engine';
import { parseItemLook } from './item-look.ts';
import { colour7 } from './layers-view.ts';

/** The look parts a layer (or a viewframe's override of one) carries, as the palette sends them. */
export type LookParts = Pick<TypeStyle, 'color' | 'mm' | 'weight' | 'opacity' | 'linetype' | 'pattern' | 'mask' | 'maskScale' | 'font' | 'italic' | 'case' | 'spacing' | 'sizePt' | 'taperMm'>;

/** One layer's resolved look (`layer_looks()`): the kind of a default layer (`null` for a layer of your own). */
export interface LayerLook extends LookParts {
  kind: string | null;
  own: boolean;
  /** Other type keys on this default layer (a symbol family's point symbols: `sym-stalactite`, ...). */
  members?: string[];
  /** The view its things are drawn in (null: a survey layer, shared by every view). */
  plane?: 'plan' | 'profile' | 'section' | null;
  /** On a drawn default layer (Plan, Profile or Sections), only the look parts set on it. */
  parts?: Partial<LookParts>;
}

/** A viewframe's override of a layer's look (Task 7): only the parts it sets. */
export type FrameLook = Partial<LookParts>;

/** Every layer's look by layer id, and which layer is each kind's default. */
export interface LayerLooks {
  byId: Map<string, LayerLook>;
  defaultOf: Map<string, string>;
}

export const NO_LAYER_LOOKS: LayerLooks = { byId: new Map(), defaultOf: new Map() };

/** Reads `layer_looks()`; anything unreadable is left out (junk reads as no layers). */
export function readLayerLooks(json: unknown): LayerLooks {
  const byId = new Map<string, LayerLook>();
  const defaultOf = new Map<string, string>();
  if (!json || typeof json !== 'object' || Array.isArray(json)) return { byId, defaultOf };
  for (const [id, v] of Object.entries(json as Record<string, unknown>)) {
    if (!v || typeof v !== 'object' || typeof (v as LayerLook).color !== 'string') continue;
    const l = v as LayerLook;
    byId.set(id, l);
    if (!l.own && typeof l.kind === 'string') defaultOf.set(l.kind, id);
  }
  // a point symbol's type falls under its family's layer (a kind with a layer of its own keeps it)
  for (const [id, l] of byId) {
    if (l.own || !Array.isArray(l.members)) continue;
    for (const m of l.members) if (typeof m === 'string' && !defaultOf.has(m)) defaultOf.set(m, id);
  }
  return { byId, defaultOf };
}

/** The layer a thing of kind `kind` is on: `layer` when the scene names one it knows (a layer of your own, or the
 *  profile or section default layer of a thing drawn there), else its kind's plan default layer (a point symbol's
 *  family's); `undefined` for a kind no layer lists. */
export function layerIdOf(kind: string, layer: string | undefined, looks: LayerLooks): string | undefined {
  if (layer && looks.byId.has(layer)) return layer;
  return looks.defaultOf.get(kind);
}

const PARTS: (keyof LookParts)[] = ['color', 'mm', 'weight', 'opacity', 'linetype', 'pattern', 'mask', 'maskScale', 'font', 'italic', 'case', 'spacing', 'sizePt', 'taperMm'];

function over<T extends object>(base: T, parts: Partial<LookParts> | undefined): T {
  if (!parts) return base;
  const out = { ...base } as Record<string, unknown>;
  for (const p of PARTS) if (parts[p] !== undefined && parts[p] !== null) out[p] = parts[p];
  return out as T;
}

/**
 * The look a sheet draws a thing of kind `kind` on layer `layer` with, before the thing's own look: its layer's look when
 * that is a layer of your own, else the kind's palette entry `kindStyle` (unchanged from before layers; on a profile or
 * section default layer with the parts set on that layer over it); then `frame`'s
 * override for that layer (keyed by layer id; a thing on its default layer is looked up by its kind's default layer id,
 * a point symbol by its family's: `members`).
 * What the look is for (`words`, `line`, `key`, `ink`) always comes from the kind. `undefined` when there is nothing to
 * draw from (an unknown kind on its default layer), as before.
 */
export function sheetBase(kind: string, kindStyle: TypeStyle | undefined, layer: string | undefined, looks: LayerLooks, frame?: Map<string, FrameLook>): TypeStyle | undefined {
  // the layer the thing is on: the scene's, else its kind's plan default (whose own parts it takes too)
  const at = layerIdOf(kind, layer, looks);
  const own = at ? looks.byId.get(at) : undefined;
  let st: TypeStyle | undefined = kindStyle;
  if (own?.own) {
    const from: TypeStyle = kindStyle ?? ({ key: kind, label: kind, ink: 'text', words: false, line: false, under_opacity: 0.4, layer: '' } as unknown as TypeStyle);
    st = over(from, own);
  } else if (own?.parts && kindStyle && Object.keys(own.parts).length) st = over(kindStyle, own.parts);
  const f = at && frame ? frame.get(at) : undefined;
  return st && f ? over(st, f) : st;
}

/** How a working view (Map, Profile, Cross Section, sketchpad) strokes a thing with the Layer looks switch on: colour
 *  (near-black shown light on a dark view, near-white dark on a light one: colour 7), weight in screen pixels at pen
 *  weight 1 (paper mm times 6, as the built-in weights are), opacity and paper pattern. */
export interface WorkingLook {
  color: string;
  mm: number;
  weight: number;
  opacity: number;
  pattern: number[];
}

/**
 * The look a working view draws a thing of kind `kind` with while the Layer looks switch is on: its layer's look (as on
 * a sheet, [`sheetBase`] with no viewframe), then the thing's own look (`look`, see item-look.ts: colour, weight,
 * opacity) on top, the colour through [`colour7`] for the theme (`dark`). Masks, words and tapers stay on sheets.
 * `undefined` when there is nothing to draw from (an unknown kind on its default layer): the caller draws it as today.
 */
export function workingLook(kind: string, kindStyle: TypeStyle | undefined, layer: string | undefined, looks: LayerLooks, look: string | undefined, dark: boolean, text?: string): WorkingLook | undefined {
  const st = sheetBase(kind, kindStyle, layer, looks);
  if (!st) return undefined;
  const item = parseItemLook(look);
  const mm = item.mm ?? (Number.isFinite(st.mm) ? st.mm : 0.3);
  return {
    color: colour7(item.color ?? st.color ?? '#111111', dark, text),
    mm,
    weight: item.mm !== null ? item.mm * 6 : Number.isFinite(st.weight) ? st.weight : mm * 6,
    opacity: item.opacity ?? (Number.isFinite(st.opacity) ? st.opacity : 1),
    pattern: Array.isArray(st.pattern) ? st.pattern : [],
  };
}
