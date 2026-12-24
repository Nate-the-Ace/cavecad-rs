// Layers in the property registry (spec 2026-12-23-layers-design, "Property registry"): the Layer a picked drawn thing
// is on (several picked: moved together, one step in the panel they were picked in), and a layer picked in the Layers
// panel as a subject of its own, with every look part that applies to the kinds on it, its Show, Lock and Plot, Name
// and Note (every edit one step in `layers`). Engine-free: the engine doors come in through `io`, so
// tests/properties.check.ts can run it.
import type { Prop, Subject, Value } from './properties.ts';
import { WEIGHTS_MM } from './style-props.ts';
import { CASES, FONTS } from './sheet-look-options.ts';

/** A look part a layer keeps (`layer_set`'s parts). */
export type LayerLookPart = 'color' | 'weight' | 'opacity' | 'linetype' | 'mask' | 'maskscale' | 'font' | 'italic' | 'case' | 'spacing' | 'size' | 'taper';
/** Anything `layer_set` sets: a switch, the name or note, or a look part. */
export type LayerSetPart = 'show' | 'lock' | 'plot' | 'name' | 'note' | LayerLookPart;

/** A layer's resolved look, as the engine lists it (`layers_list`'s `look`). */
export interface LayerLook {
  color: string;
  mm: number;
  opacity: number;
  linetype: string;
  mask: boolean;
  maskScale: number;
  font: string;
  italic: boolean;
  case: string;
  spacing: number;
  sizePt: number;
  taperMm: number;
}

/** What the layer settings read from a picked layer: its row, and which look parts apply to the kinds on it. */
export interface LayerData {
  id: string;
  /** What it reads inside its view's group (`Wall`). */
  name: string;
  /** What it reads everywhere else (`Profile wall`). */
  full?: string;
  /** The view its things are drawn in (null: a survey or media layer, shared by every view). */
  plane?: 'plan' | 'profile' | 'section' | null;
  own: boolean;
  /** The kind a default layer is of (`wall`), null for a layer of your own. */
  kind: string | null;
  count: number;
  show: boolean;
  lock: boolean;
  plot: boolean;
  note: string;
  /** Null for a layer with no look (the survey's stations, scans, photos). */
  look: LayerLook | null;
  /** The look parts that apply to its kinds (`partsFor`). */
  parts: LayerLookPart[];
}

/** What a kind of thing draws with, as Map Style knows it (the palette's `words` and `line`, and whether a mask goes behind it). */
export interface KindTraits {
  /** Words (text, leaders, passage names): size, font, italic, case and spacing. */
  words: boolean;
  /** An open line kind: taper. */
  line: boolean;
  /** Symbols and words: a mask behind them. */
  mask: boolean;
  /** A leader: words, and a line with a thickness and pattern besides. */
  leader?: boolean;
}

/** The look parts that apply to a layer holding things of these kinds: colour and transparency for any; thickness and
 *  pattern for anything with a line (not plain words); the mask for symbols and words; the words parts for words; the
 *  taper for open lines. None for no kinds (a layer with no look). Mirrors the Kind group Map Style had. */
export function partsFor(kinds: KindTraits[]): LayerLookPart[] {
  if (!kinds.length) return [];
  const out: LayerLookPart[] = ['color', 'opacity'];
  if (kinds.some((k) => !k.words || k.leader)) out.push('weight', 'linetype');
  if (kinds.some((k) => k.line && !k.words)) out.push('taper');
  if (kinds.some((k) => k.mask)) out.push('mask', 'maskscale');
  if (kinds.some((k) => k.words)) out.push('size', 'font', 'italic', 'case', 'spacing');
  return out;
}

/** The layer `value` names among `targets`: by id, else by name, short (`Wall`) or full (`Profile wall`), with case and
 *  outer spaces ignored; null for none. A shortcut's Layer is a name (shortcuts follow the account into every cave) or
 *  an id; `targets` are the layers the drawn thing may move onto, all of its own view, so a short name matches within
 *  the view it was drawn in. */
export function matchLayer(value: string, targets: { id: string; name: string; full?: string }[]): string | null {
  const v = value.trim();
  if (!v) return null;
  const byId = targets.find((t) => t.id === v);
  if (byId) return byId.id;
  const low = v.toLowerCase();
  const is = (n: string | undefined) => !!n && n.trim().toLowerCase() === low;
  return targets.find((t) => is(t.full))?.id ?? targets.find((t) => is(t.name))?.id ?? null;
}

/** The doors the Layer property of drawn things needs. */
export interface MoveIO {
  /** The layers the things `ids` may all be moved onto (`layer_move_targets`). */
  targets(ids: string[]): { id: string; name: string; full?: string }[];
  /** Moves `ids` onto `layer` as one step in `scope` (`layer_move`). */
  move(ids: string[], layer: string, scope: string): string;
  /** A layer's name, by id ('' when unknown). */
  nameOf(layer: string): string;
}

/**
 * The Layer a drawn thing is on (`layerOf`: its effective layer id), offered as the layers every picked thing may move
 * onto. Several picked: one move per panel they were picked in (`scopeOf`), so a change is one step in each.
 */
export function layerMoveProp<S extends Subject>(io: MoveIO, isDrawn: (s: S) => boolean, layerOf: (s: S) => string | null, scopeOf: (s: S) => string): Prop<S> {
  const moveAll = (subjects: S[], v: Value): string => {
    const layer = typeof v === 'string' ? v.trim() : '';
    if (!layer) return 'error: pick a layer';
    const byScope = new Map<string, string[]>();
    for (const s of subjects) byScope.set(scopeOf(s), [...(byScope.get(scopeOf(s)) ?? []), s.id]);
    let out = 'ok';
    for (const [scope, ids] of byScope) {
      const r = io.move(ids, layer, scope);
      if (r.startsWith('error')) out = r;
    }
    return out;
  };
  return {
    id: 'drawn.layer',
    label: 'Layer',
    group: 'Layer',
    control: 'select',
    // the layers the engine's move accepts for all of them, and the one they share when it is not among those (so the
    // select never shows blank)
    options: (subjects) => {
      const list = subjects?.length ? io.targets(subjects.map((s) => s.id)) : [];
      const out = list.map((t): [string, string] => [t.id, t.full || t.name || 'Unnamed layer']);
      const on = subjects?.length ? layerOf(subjects[0]) : null;
      if (on && subjects!.every((s) => layerOf(s) === on) && !out.some(([v]) => v === on)) out.push([on, io.nameOf(on) || 'Unnamed layer']);
      return out;
    },
    applies: isDrawn,
    read: (s) => layerOf(s),
    write: (s, v) => moveAll([s], v),
    writeMany: moveAll,
  };
}

/** The doors a picked layer's settings need. */
export interface LayerIO {
  /** `layer_set`: one step in `layers`. */
  set(id: string, part: LayerSetPart, value: string): string;
  /** The line patterns a layer may take, as [value, label]: the built-in ones, then the caver's own (`pat:<name>`). */
  linetypes(): [string, string][];
}

/** The ranges the engine holds a look's numbers to (cave_style: `WEIGHT_RANGE_MM`, mask scale, spacing, size, taper). */
export const LAYER_RANGES = { weight: [0.05, 3], maskscale: [1, 3], spacing: [0, 1], size: [4, 40], taper: [0, 10] } as const;

const clamp = (n: number, [lo, hi]: readonly [number, number]) => Math.min(hi, Math.max(lo, n));
const round = (n: number, places: number) => Math.round(n * 10 ** places) / 10 ** places;
const HEX = /^#?[0-9a-f]{6}$/i;
const numberOf = (v: Value): number | null => {
  if (typeof v === 'boolean' || v === null) return null;
  const n = typeof v === 'number' ? v : v.trim() !== '' ? Number(v) : NaN;
  return Number.isFinite(n) ? n : null;
};
const bit = (v: Value) => (v ? '1' : '0');

/** A picked layer's settings: Name (one at a time), Show / Lock / Plot, the look parts its kinds use, and its Note. */
export function layerProps<S extends Subject>(io: LayerIO, dataOf: (s: S) => LayerData): Prop<S>[] {
  const isLayer = (s: S) => s.type === 'layer';
  const has = (part: LayerLookPart) => (s: S) => isLayer(s) && !!dataOf(s).look && dataOf(s).parts.includes(part);
  const look = (s: S): LayerLook => dataOf(s).look!;
  const setNumber = (s: S, part: LayerLookPart, v: Value, range: readonly [number, number], toStored: (n: number) => number = (n) => n): string => {
    const n = numberOf(v);
    return n === null ? 'error: not a number' : io.set(s.id, part, String(toStored(clamp(n, range))));
  };
  const switchProp = (part: 'show' | 'lock' | 'plot', label: string): Prop<S> => ({
    id: `layer.${part}`, label, group: 'Layer', control: 'toggle', look: 'button', applies: isLayer,
    read: (s) => dataOf(s)[part],
    write: (s, v) => io.set(s.id, part, bit(v)),
  });
  const onOff = (part: 'mask' | 'italic', label: string, face?: string): Prop<S> => ({
    id: `layer.${part}`, label, group: part === 'italic' ? 'Text format' : 'Look', control: 'toggle', look: 'button', ...(face ? { face } : {}), applies: has(part),
    read: (s) => look(s)[part],
    write: (s, v) => io.set(s.id, part, bit(v)),
  });
  return [
    {
      id: 'layer.name', label: 'Name', group: 'Name', control: 'text', one: true, applies: isLayer,
      read: (s) => dataOf(s).name,
      write: (s, v) => {
        const t = String(v ?? '').trim();
        return t ? io.set(s.id, 'name', t) : 'error: a layer needs a name';
      },
    },
    switchProp('show', 'Show'),
    switchProp('lock', 'Lock'),
    switchProp('plot', 'Plot'),
    {
      id: 'layer.color', label: 'Colour', group: 'Look', control: 'color', applies: has('color'),
      read: (s) => look(s).color,
      write: (s, v) => {
        const t = typeof v === 'string' ? v.trim() : '';
        // Auto: a layer of your own follows the plain look again; a built-in layer's colour is its kind's, so it keeps one
        // a profile or section built-in layer cleared follows its kind's colour again (as the plan layer has it)
        const follows = dataOf(s).own || (!!dataOf(s).plane && dataOf(s).plane !== 'plan');
        if (t === '' || v === null) return follows ? io.set(s.id, 'color', '') : 'error: a built-in layer always has a colour';
        return HEX.test(t) ? io.set(s.id, 'color', (t.startsWith('#') ? t : `#${t}`).toLowerCase()) : 'error: not a colour';
      },
    },
    {
      id: 'layer.weight', label: 'Thickness', group: 'Look', control: 'select', applies: has('weight'),
      // the usual thicknesses, and any other one a picked layer already has
      options: (subjects) => {
        const extra = (subjects ?? []).filter((s) => !!dataOf(s).look).map((s) => look(s).mm).filter((m) => !WEIGHTS_MM.includes(m));
        return [...new Set([...WEIGHTS_MM, ...extra])].sort((a, b) => a - b).map((w): [string, string] => [String(w), `${w} mm`]);
      },
      // a select's value is its option's text: the same text for the same thickness, so equal layers do not read VARIOUS
      read: (s) => String(look(s).mm),
      write: (s, v) => setNumber(s, 'weight', v, LAYER_RANGES.weight, (n) => round(n, 3)),
    },
    {
      id: 'layer.opacity', label: 'Transparency', group: 'Look', control: 'range', min: 0, max: 90, step: 5, format: (v: number) => `${Math.round(v)} %`, applies: has('opacity'),
      read: (s) => Math.round((1 - look(s).opacity) * 100),
      write: (s, v) => setNumber(s, 'opacity', v, [0, 100], (n) => round(1 - n / 100, 3)),
    },
    {
      id: 'layer.linetype', label: 'Pattern', group: 'Look', control: 'select', applies: has('linetype'),
      // and the one a picked layer has when it is not offered (a pattern since removed from the library)
      options: (subjects) => {
        const all = io.linetypes();
        for (const s of subjects ?? []) {
          const lt = dataOf(s).look?.linetype;
          if (lt && !all.some(([v]) => v === lt)) all.push([lt, lt.replace(/^pat:/, '')]);
        }
        return all;
      },
      read: (s) => look(s).linetype,
      write: (s, v) => {
        const t = String(v ?? '').trim();
        return t ? io.set(s.id, 'linetype', t) : 'error: pick a pattern';
      },
    },
    {
      id: 'layer.taper', label: 'Taper ends', group: 'Look', control: 'range', min: LAYER_RANGES.taper[0], max: LAYER_RANGES.taper[1], step: 0.5, format: (v: number) => `${v.toFixed(1)} mm`, applies: has('taper'),
      read: (s) => look(s).taperMm,
      write: (s, v) => setNumber(s, 'taper', v, LAYER_RANGES.taper),
    },
    onOff('mask', 'Mask'),
    {
      id: 'layer.maskscale', label: 'Mask size', group: 'Look', control: 'range', min: LAYER_RANGES.maskscale[0], max: LAYER_RANGES.maskscale[1], step: 0.05, format: (v: number) => `× ${v.toFixed(2)}`, applies: has('maskscale'),
      disabled: (s) => (look(s).mask ? null : 'Mask is off'),
      read: (s) => look(s).maskScale,
      write: (s, v) => setNumber(s, 'maskscale', v, LAYER_RANGES.maskscale, (n) => round(n, 3)),
    },
    {
      id: 'layer.size', label: 'Size', group: 'Text format', control: 'range', min: LAYER_RANGES.size[0], max: LAYER_RANGES.size[1], step: 0.5, format: (v: number) => `${v} pt`, applies: has('size'),
      read: (s) => look(s).sizePt,
      write: (s, v) => setNumber(s, 'size', v, LAYER_RANGES.size),
    },
    {
      id: 'layer.font', label: 'Font', group: 'Text format', control: 'select', applies: has('font'),
      options: () => FONTS.map(([v, t]): [string, string] => [v, t]),
      read: (s) => look(s).font,
      write: (s, v) => {
        const t = String(v ?? '').trim();
        return FONTS.some(([f]) => f === t) ? io.set(s.id, 'font', t) : 'error: Font is Sans, Serif, Mono or Condensed';
      },
    },
    onOff('italic', 'Italic', 'I'),
    {
      id: 'layer.case', label: 'Case', group: 'Text format', control: 'select', applies: has('case'),
      options: () => CASES.map(([v, t]): [string, string] => [v, t]),
      read: (s) => look(s).case,
      write: (s, v) => {
        const t = String(v ?? '').trim();
        return CASES.some(([c]) => c === t) ? io.set(s.id, 'case', t) : 'error: Case is As typed, UPPER or Small caps';
      },
    },
    {
      id: 'layer.spacing', label: 'Letter spacing', group: 'Text format', control: 'range', min: LAYER_RANGES.spacing[0], max: LAYER_RANGES.spacing[1], step: 0.05, format: (v: number) => `${v.toFixed(2)} em`, applies: has('spacing'),
      read: (s) => look(s).spacing,
      write: (s, v) => setNumber(s, 'spacing', v, LAYER_RANGES.spacing, (n) => round(n, 3)),
    },
    {
      id: 'layer.note', label: 'Note', group: 'Note', control: 'note', applies: isLayer,
      read: (s) => dataOf(s).note,
      write: (s, v) => io.set(s.id, 'note', String(v ?? '')),
    },
  ];
}
