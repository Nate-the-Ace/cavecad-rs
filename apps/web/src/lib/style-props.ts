// Map Style per-item properties (spec 2026-12-22-map-style-design): a drawn thing's own Colour, Thickness (paper mm),
// Transparency and, for symbols, words and leaders, its Mask and Mask size, and for words its Font and Italic (spec
// 2026-12-23-sheet-words-ink W4), each By Kind until set. They apply only to
// things picked on a sheet (`source: 'sheet'`), never to picks in the Map or other working views. Engine-free: the
// engine door comes in through `io`.
import type { Prop, Subject, Value } from './properties.ts';
import { FONTS, parseItemLook } from './item-look.ts';

/** The value a property reads and writes for "follow the kind". */
export const BY_KIND = '';

export type LookPart = 'color' | 'weight' | 'opacity' | 'mask' | 'maskscale' | 'font' | 'italic';

export interface StyleIO<S> {
  isDrawn: (s: S) => boolean;
  /** Symbols, words and leaders: the things a mask goes behind. */
  isMaskable: (s: S) => boolean;
  /** The subject's own look text (`#rrggbb;mm;opacity;mask;maskscale`, item-look.ts). */
  lookOf: (s: S) => string | undefined;
  /** Words kinds (text, leaders, passage names, labels): the things with a Font and Italic of their own. */
  isWords?: (s: S) => boolean;
  /** Whether the subject's kind has a mask in the cave's Map Style (what By Kind gives). */
  kindMask?: (s: S) => boolean;
  setLineLook: (id: string, part: LookPart, value: string) => string;
}

/** The thickness choices offered, paper mm. */
export const WEIGHTS_MM = [0.1, 0.13, 0.18, 0.25, 0.35, 0.5, 0.7, 1, 1.4, 2];
/** The ranges the engine holds a look's numbers to (cave-style `WEIGHT_RANGE_MM`, `MASK_SCALE_RANGE`). */
export const WEIGHT_RANGE_MM: [number, number] = [0.05, 3];
export const MASK_SCALE_RANGE: [number, number] = [1, 3];
/** The Font choices: By Kind, then the four families (cave_style::Font). */
export const FONT_CHOICES: [string, string][] = [[BY_KIND, 'By Kind'], ['sans', 'Sans'], ['serif', 'Serif'], ['mono', 'Mono'], ['cond', 'Condensed']];
/** Transparency in percent (opacity 1 is 0 %). */
export const TRANSPARENCY_RANGE: [number, number] = [0, 100];

const HEX = /^#?[0-9a-f]{6}$/i;
const clamp = (n: number, [lo, hi]: [number, number]) => Math.min(hi, Math.max(lo, n));
const round = (n: number, places: number) => Math.round(n * 10 ** places) / 10 ** places;
const isByKind = (v: Value) => v === BY_KIND || v === null;
/** A written number, or null when it is not one. */
const numberOf = (v: Value): number | null => {
  if (typeof v === 'boolean') return null;
  const n = typeof v === 'number' ? v : typeof v === 'string' && v.trim() !== '' ? Number(v) : NaN;
  return Number.isFinite(n) ? n : null;
};
const NOT_A_NUMBER = 'error: not a number';

/** True for a thing picked on a sheet: the Look is a sheet setting (spec 2026-12-22-map-style redirect R4), so a line
 *  picked on the Map or another working view never shows it. */
export const onSheet = (s: Subject): boolean => s.source === 'sheet';

export function styleProps<S extends Subject>(io: StyleIO<S>): Prop<S>[] {
  const drawnOnSheet = (s: S) => onSheet(s) && io.isDrawn(s);
  const maskableOnSheet = (s: S) => onSheet(s) && io.isMaskable(s);
  const wordsOnSheet = (s: S) => onSheet(s) && !!io.isWords?.(s);
  const own = (s: S) => parseItemLook(io.lookOf(s));
  /** Writes a number part held to `range` (By Kind clears it); a value that is no number is refused before the engine. */
  const writeNumber = (s: S, part: LookPart, v: Value, range: [number, number], toStored: (n: number) => number = (n) => n): string => {
    if (isByKind(v)) return io.setLineLook(s.id, part, BY_KIND);
    const n = numberOf(v);
    if (n === null) return NOT_A_NUMBER;
    return io.setLineLook(s.id, part, String(toStored(clamp(n, range))));
  };
  const maskOn = (s: S) => own(s).mask ?? io.kindMask?.(s) ?? false;
  return [
    {
      id: 'look.color', label: 'Colour', group: 'Look', control: 'color', byKind: true, applies: drawnOnSheet,
      read: (s) => own(s).color ?? BY_KIND,
      write: (s, v) => {
        if (isByKind(v)) return io.setLineLook(s.id, 'color', BY_KIND);
        const t = typeof v === 'string' ? v.trim() : '';
        if (!HEX.test(t)) return 'error: not a colour';
        return io.setLineLook(s.id, 'color', (t.startsWith('#') ? t : `#${t}`).toLowerCase());
      },
    },
    {
      id: 'look.weight', label: 'Thickness', group: 'Look', control: 'select', applies: drawnOnSheet,
      // the usual thicknesses, and any other one a picked thing already has
      options: (subjects) => {
        const extra = (subjects ?? []).map((s) => own(s).mm).filter((m): m is number => m !== null && !WEIGHTS_MM.includes(m));
        const all = [...new Set([...WEIGHTS_MM, ...extra])].sort((a, b) => a - b);
        return [[BY_KIND, 'By Kind'], ...all.map((w): [string, string] => [String(w), `${w} mm`])];
      },
      read: (s) => own(s).mm ?? BY_KIND,
      write: (s, v) => writeNumber(s, 'weight', v, WEIGHT_RANGE_MM, (n) => round(n, 3)),
    },
    {
      id: 'look.opacity', label: 'Transparency', group: 'Look', control: 'range', min: 0, max: 90, step: 5, byKind: true,
      format: (v: number) => `${Math.round(v)} %`, applies: drawnOnSheet,
      read: (s) => {
        const o = own(s).opacity;
        return o === null ? BY_KIND : Math.round((1 - o) * 100);
      },
      write: (s, v) => writeNumber(s, 'opacity', v, TRANSPARENCY_RANGE, (n) => round(1 - n / 100, 3)),
    },
    {
      id: 'look.mask', label: 'Mask', group: 'Look', control: 'select', applies: maskableOnSheet,
      options: () => [[BY_KIND, 'By Kind'], ['1', 'On'], ['0', 'Off']],
      read: (s) => {
        const m = own(s).mask;
        return m === null ? BY_KIND : m ? '1' : '0';
      },
      write: (s, v) => {
        if (isByKind(v)) return io.setLineLook(s.id, 'mask', BY_KIND);
        const t = v === true ? '1' : v === false ? '0' : String(v).trim();
        return t === '1' || t === '0' ? io.setLineLook(s.id, 'mask', t) : 'error: Mask is On, Off or By Kind';
      },
    },
    {
      id: 'look.maskscale', label: 'Mask size', group: 'Look', control: 'range', min: MASK_SCALE_RANGE[0], max: MASK_SCALE_RANGE[1], step: 0.05, byKind: true,
      format: (v: number) => `× ${v.toFixed(2)}`, applies: maskableOnSheet,
      disabled: (s) => (maskOn(s) ? null : 'Mask is off'),
      read: (s) => own(s).maskScale ?? BY_KIND,
      write: (s, v) => writeNumber(s, 'maskscale', v, MASK_SCALE_RANGE, (n) => round(n, 3)),
    },
    {
      id: 'look.font', label: 'Font', group: 'Look', control: 'select', applies: wordsOnSheet,
      options: () => FONT_CHOICES,
      read: (s) => own(s).font ?? BY_KIND,
      write: (s, v) => {
        if (isByKind(v)) return io.setLineLook(s.id, 'font', BY_KIND);
        const t = String(v).trim();
        return (FONTS as readonly string[]).includes(t) ? io.setLineLook(s.id, 'font', t) : 'error: Font is Sans, Serif, Mono, Condensed or By Kind';
      },
    },
    {
      id: 'look.italic', label: 'Italic', group: 'Look', control: 'select', applies: wordsOnSheet,
      options: () => [[BY_KIND, 'By Kind'], ['1', 'On'], ['0', 'Off']],
      read: (s) => {
        const i = own(s).italic;
        return i === null ? BY_KIND : i ? '1' : '0';
      },
      write: (s, v) => {
        if (isByKind(v)) return io.setLineLook(s.id, 'italic', BY_KIND);
        const t = v === true ? '1' : v === false ? '0' : String(v).trim();
        return t === '1' || t === '0' ? io.setLineLook(s.id, 'italic', t) : 'error: Italic is On, Off or By Kind';
      },
    },
  ] as Prop<S>[];
}
