// What a viewframe on a sheet does to layers (spec 2026-12-23-layers-design, "Viewframe overrides"), like AutoCAD's
// viewport overrides: VP Show hides a layer in that frame only, a VP look (colour, weight, linetype, opacity) changes it
// there only, and trip overrides hide a trip's things (or one trip's things on one layer) there only. What the cave hides
// never reaches a sheet (the engine leaves it out of the scene), so no frame can show it. Plot off is drawn in the
// preview and left out only when printing. Engine-free so it can be checked on its own.
import type { FrameLook } from './layer-looks';

/** One layer's override in one frame (cave-sheet's `FrameLayer`): each part absent follows the layer. */
export interface FrameLayer {
  show?: boolean;
  color?: string;
  /** Paper millimetres. */
  weight?: number;
  linetype?: string;
  /** 0 to 1. */
  opacity?: number;
}

/** A frame as a sheet draws it: its overrides by layer id, and the things its trip overrides hide. */
export interface FrameOverrides {
  layers?: Record<string, FrameLayer>;
  hide?: string[];
  /** Trips whose survey walls and passage the frame leaves out (they have no id: the sheet builds them again without). */
  drop?: string[];
}

/** What a printed sheet leaves out (`sheetNoPlot`): layers with Plot off, and things that do not plot. */
export interface NoPlot {
  layers: string[];
  things: string[];
  /** Trips whose survey walls in plan do not plot. */
  trips?: string[];
  /** Trips whose profile walls do not plot. */
  profile_trips?: string[];
}

export const PLOTS_ALL: NoPlot = { layers: [], things: [] };

/** True when a frame's VP Show hides layer `layer`. */
export const vpHidden = (f: FrameOverrides | null | undefined, layer: string | undefined): boolean => !!layer && f?.layers?.[layer]?.show === false;

/**
 * The test a sheet draws (and picks) each thing through in one frame (`f` null: the quick sheet, no frame): a thing on
 * layer `layer` (absent: not known) with id `id` (absent: a drawing the survey makes) shows unless the frame's VP Show
 * hides its layer or a trip override hides it, or, when `printing`, it or its layer does not plot.
 */
export function frameShows(f: FrameOverrides | null | undefined, printing = false, noplot: NoPlot = PLOTS_ALL): (layer?: string, id?: string) => boolean {
  const hide = new Set(f?.hide ?? []);
  const npLayers = new Set(printing ? noplot.layers : []);
  const npThings = new Set(printing ? noplot.things : []);
  return (layer, id) => {
    if (vpHidden(f, layer)) return false;
    if (id && hide.has(id)) return false;
    if (layer && npLayers.has(layer)) return false;
    if (id && npThings.has(id)) return false;
    return true;
  };
}

/**
 * A frame's VP looks as the sheet's look resolver takes them (`looks(_, true, frame)` in ink.ts), by layer id: VP colour,
 * VP weight (paper mm), VP opacity and VP linetype (its pattern from `patternOf`, when known). Layers with only VP Show
 * are left out.
 */
export function frameLooks(f: FrameOverrides | null | undefined, patternOf: (linetype: string) => number[] | undefined = () => undefined): Map<string, FrameLook> {
  const out = new Map<string, FrameLook>();
  for (const [id, l] of Object.entries(f?.layers ?? {})) {
    const look: FrameLook = {};
    if (!l || typeof l !== 'object') continue;
    // values that arrive by other doors (a whole sheet stored at once) are not checked there: only good ones are used
    if (typeof l.color === 'string' && /^#[0-9a-f]{6}$/i.test(l.color)) look.color = l.color;
    if (typeof l.weight === 'number' && Number.isFinite(l.weight) && l.weight > 0 && l.weight <= 10) look.mm = l.weight;
    if (typeof l.opacity === 'number' && Number.isFinite(l.opacity) && l.opacity >= 0 && l.opacity <= 1) look.opacity = l.opacity;
    if (typeof l.linetype === 'string' && l.linetype.trim()) {
      look.linetype = l.linetype;
      const p = l.linetype === 'solid' ? [] : patternOf(l.linetype);
      if (p) look.pattern = p;
    }
    if (Object.keys(look).length) out.set(id, look);
  }
  return out;
}

/** A Shows family's state in a frame from VP Show of its layers: shown (none hidden), hidden (all), or `mixed`. */
export function familyShown(f: FrameOverrides | null | undefined, layers: readonly string[]): boolean | 'mixed' {
  if (!layers.length) return true;
  const n = layers.filter((l) => vpHidden(f, l)).length;
  return n === 0 ? true : n === layers.length ? false : 'mixed';
}

/** The `layers` patch (FrameEdit) that switches VP Show of every layer in `layers`: off, or back to the layer (cleared). */
export function vpShowPatch(layers: readonly string[], show: boolean): Record<string, { show: boolean | null }> {
  const out: Record<string, { show: boolean | null }> = {};
  for (const l of layers) out[l] = { show: show ? null : false };
  return out;
}

/**
 * The trips whose survey walls (and passage floor; in a profile frame, its ceiling and floor) a frame leaves out: its
 * own trip overrides (`drop`, from the engine) and, when `printing`, the trips whose walls do not plot. Sorted, each
 * once; empty when nothing is left out (the sheet then draws the walls it has).
 */
export function surveyDrops(f: FrameOverrides | null | undefined, printing = false, noplot: NoPlot = PLOTS_ALL, profile = false): string[] {
  const out = new Set(f?.drop ?? []);
  if (printing) for (const t of (profile ? noplot.profile_trips : noplot.trips) ?? []) out.add(t);
  return [...out].sort();
}

/** The legend's entries a sheet prints: when `printing`, an entry whose layer (its own `layer`, else `layerOf` its kind)
 *  has Plot off is left out; the preview lists them all. */
export function printedLegend<T extends { kind: string; layer?: string }>(entries: readonly T[], printing: boolean, noplot: NoPlot, layerOf: (kind: string) => string | undefined): T[] {
  if (!printing || !noplot.layers.length) return [...entries];
  const off = new Set(noplot.layers);
  return entries.filter((e) => {
    const l = e.layer || layerOf(e.kind);
    return !(l && off.has(l));
  });
}
