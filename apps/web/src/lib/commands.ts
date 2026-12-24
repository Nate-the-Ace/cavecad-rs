// What a running command offers to set. A command that is running (a drawing tool today; more
// later) gets a contextual tab in the ribbon listing its options, defined here as data so the
// ribbon can show any command's settings the same way and every consumer reads the same values.

import { formatLength, type Units } from './units.ts';

export type OptionDef =
  | { id: string; label: string; hint: string; kind: 'range'; min: number; max: number; step: number; default: number; show: (v: number, units: Units) => string }
  | { id: string; label: string; hint: string; kind: 'toggle'; default: boolean }
  | { id: string; label: string; hint: string; kind: 'text'; default: string; placeholder: string };

/** How closely a drawn curve follows the hand: the tolerance, in screen pixels, a freehand stroke is reduced within. */
export function tolerancePx(detail: number): number {
  const d = Math.min(10, Math.max(1, detail));
  return 8 * Math.pow(0.075, (d - 1) / 9); // 1 -> 8 px (few points), 5 -> 2.7 px, 10 -> 0.6 px (follows the hand)
}

/** The options every drawing tool shares. */
export const DRAW_OPTIONS: OptionDef[] = [
  {
    id: 'detail',
    label: 'Curve detail',
    hint: 'How many fit points a drawn curve keeps. Low gives few points and a smooth, easy-to-edit curve; high follows your hand closely.',
    kind: 'range',
    min: 1,
    max: 10,
    step: 1,
    default: 5,
    show: (v) => (v <= 3 ? 'Few points' : v >= 8 ? 'Close' : 'Balanced'),
  },
  {
    id: 'close',
    label: 'Close curve',
    hint: 'Draw each curve as a closed loop: it runs from its last point back to its first, smoothly. A loop needs at least three points.',
    kind: 'toggle',
    default: false,
  },
  {
    id: 'finger',
    label: 'Draw with finger',
    hint: 'A single finger draws while a tool is running; two fingers pan and zoom. Turn off to draw with a pen only and pan with one finger.',
    kind: 'toggle',
    default: true,
  },
  {
    id: 'pressure',
    label: 'Pen pressure',
    hint: 'Pressing harder draws a thicker line. It changes how the line looks, never where it is.',
    kind: 'toggle',
    default: true,
  },
];

/**
 * The drawing options that are preferences, not per-drawing choices: the phone keeps them in Settings > Sketch and
 * leaves them out of its slim options strip (the desktop ribbon still shows them with the tool).
 */
export const DRAWING_DEFAULT_IDS: readonly string[] = ['detail', 'finger', 'pressure'];

/** The drawing preferences as the very same defs the ribbon shows (ids, ranges and defaults stay in step). */
export const drawingDefaults = (): OptionDef[] => DRAW_OPTIONS.filter((d) => DRAWING_DEFAULT_IDS.includes(d.id));

/** A command's options without the ones named in `omit` (the phone strip leaves the drawing preferences out). */
export const optionsWithout = (command: string, omit: readonly string[]): OptionDef[] => optionsFor(command).filter((d) => !omit.includes(d.id));

/** The options of a placing-a-symbol command: its label and how big a click makes it (a drag sets size and direction). Two rows only, to fit the ribbon; "Draw with finger" keeps the value set on a line tool. */
export const SYMBOL_OPTIONS: OptionDef[] = [
  {
    id: 'symbolSize',
    label: 'Size',
    hint: 'How big a symbol is when you just click. Drag instead to set its size and which way it points: the line you drag is its radius and its up.',
    kind: 'range',
    min: 0.25,
    max: 6,
    step: 0.25,
    default: 1.5,
    show: (v, units) => formatLength(v, units, 2),
  },
  {
    id: 'label',
    label: 'Label',
    hint: 'Words to put beside each symbol you place (a dip, a depth, a number). Leave empty for none. You can change a placed symbol\'s label by selecting it.',
    kind: 'text',
    default: '',
    placeholder: 'e.g. 30',
  },
];

/** The options of the Text tool: the words, and how big a click makes them (a drag sets size and direction). */
export const TEXT_OPTIONS: OptionDef[] = [
  {
    id: 'label',
    label: 'Text',
    hint: 'The words to place. Click to place them at the chosen size; drag to set their size and direction.',
    kind: 'text',
    default: '',
    placeholder: 'Type the text, then click in a view',
  },
  SYMBOL_OPTIONS[0],
];

/** The options of the Passage name tool: a line tool's, without Close curve (a passage name is never a loop). */
export const NAME_OPTIONS: OptionDef[] = DRAW_OPTIONS.filter((d) => d.id !== 'close');

/** The options of an area fill: how closely the outline follows the hand. Always a loop. */
export const FILL_OPTIONS: OptionDef[] = [DRAW_OPTIONS[0], DRAW_OPTIONS[2]];

/** The breakdown brush's options: how wide it is and how thick the rock lies. */
export const BRUSH_OPTIONS: OptionDef[] = [
  {
    id: 'brushSize',
    label: 'Brush width',
    hint: 'How wide a band of ground one stroke covers. The brush stops at passage walls (measured and drawn), so it never spills into the next passage.',
    kind: 'range',
    min: 0.5,
    max: 10,
    step: 0.25,
    default: 3,
    show: (v, units) => formatLength(v, units, 2),
  },
  {
    id: 'brushDensity',
    label: 'How thick',
    hint: 'How closely the rocks lie: 1 is the usual spread; higher packs them tighter. You can change it later on a selected area.',
    kind: 'range',
    min: 0.25,
    max: 3,
    step: 0.25,
    default: 1,
    show: (v) => `${v}x`,
  },
  DRAW_OPTIONS[2],
];

/** The Eraser's options: how wide it is, and whether a pen's side button erases too. */
export const ERASER_OPTIONS: OptionDef[] = [
  {
    id: 'eraserSize',
    label: 'Size',
    hint: 'How wide the eraser is on the printed page, at the drawing scale. The circle under the pointer shows it on screen.',
    kind: 'range',
    min: 1,
    max: 20,
    step: 0.5,
    default: 4,
    show: (v) => `${v} mm`,
  },
  {
    id: 'penButtonErases',
    label: 'Pen side button erases',
    hint: 'For pens with no eraser end (a Samsung S Pen, for one). When on, holding the side button while the pen touches erases instead of opening the right-click menu.',
    kind: 'toggle',
    default: false,
  },
];

/** Trim's one option: how near a line a tap must land to pick it (the Eraser's size, which it shares). */
export const TRIM_OPTIONS: OptionDef[] = [
  {
    ...ERASER_OPTIONS[0],
    label: 'Reach',
    hint: 'How near a line a tap must land to trim it, on the printed page at the drawing scale. Shared with the Eraser size.',
  },
];

/** The command id of Walls from clips (its contextual tab and its function in the catalogue). */
export const CLIP_WALLS = 'clipWalls';

/**
 * The options of Walls from clips (spec 2026-12-12-clip-lidar, Decision 2): which views get guides, where the cut is
 * (metres; the ribbon asks for them with `LengthField`s in the person's units) and whether picks snap to the guides.
 */
export const CLIP_WALLS_OPTIONS: OptionDef[] = [
  { id: 'wallsPlan', label: 'Plan', hint: 'Wall guides on the Map: the clips\' points at the cut height, as the walls either side of the passage.', kind: 'toggle', default: true },
  { id: 'wallsProfile', label: 'Profile', hint: 'Floor and ceiling guides in the Profile, along the passage through the station.', kind: 'toggle', default: true },
  { id: 'wallsSection', label: 'Section', hint: 'The passage outline in the Cross Section at the station.', kind: 'toggle', default: true },
  { id: 'wallsHeight', label: 'Height above station', hint: 'How far above the station the plan cut is taken.', kind: 'range', min: -5, max: 10, step: 0.1, default: 1, show: (v, units) => formatLength(v, units, 2) },
  { id: 'wallsSlice', label: 'Slice', hint: 'How thick the cut is: the points within half of it above and below the height (and either side of the section plane).', kind: 'range', min: 0.05, max: 3, step: 0.05, default: 0.3, show: (v, units) => formatLength(v, units, 2) },
  { id: 'wallsSnap', label: 'Snap to guides', hint: 'Points you pick in the Map, Profile and Cross Section snap to the guides.', kind: 'toggle', default: true },
];

/** The options of a running command (`wall`, `ledge`, ...), or none. */
export function optionsFor(command: string): OptionDef[] {
  if (!command) return [];
  if (command === CLIP_WALLS) return CLIP_WALLS_OPTIONS;
  if (command === 'eraser') return ERASER_OPTIONS;
  if (command === 'trim') return TRIM_OPTIONS;
  if (command === 'text' || command === 'callout') return TEXT_OPTIONS;
  if (command === 'name') return NAME_OPTIONS;
  if (command.startsWith('fill-')) return FILL_OPTIONS;
  if (command.startsWith('brush-')) return BRUSH_OPTIONS;
  return command.startsWith('sym-') ? SYMBOL_OPTIONS : DRAW_OPTIONS;
}
