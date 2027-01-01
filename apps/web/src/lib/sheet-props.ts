// The settings of viewframes, section grids and stored sheets as registry properties (spec
// 2026-12-14-sheets-frames-registry). This file holds what a subject of each kind carries and the helpers the
// properties share; the properties themselves are added beside them (frameProps, gridProps, sheetProps, titleProps).
// Engine-free (the engine comes in as small IO interfaces), so the rules are checked in Node.
import { MIXED, type Prop, type Subject, type Value } from './properties.ts';
import type { FrameEdit, GridPatch, RunInfo, SectionGridParams, SheetEdit, TitleValue } from './engine';
import { parseScale } from './sheet-scale.ts';
import { familyShown, vpShowPatch, type FrameLayer } from './frame-layers.ts';

/** A picked viewframe: which sheet it is on, that sheet's name and grid (a section cell's), and the frame as stored. */
export interface FrameData {
  sheet: string;
  sheetName: string;
  /** The section grid that made the sheet, or ''. */
  group: string;
  frame: { id: string; feet_per_inch: number; twist: number; locked: boolean; hidden: string[]; label: string; label_at?: string; shows: string; layers?: Record<string, FrameLayer>; trips?: Record<string, boolean> };
}
/** A title block's typed words and what each field prints now (typed or the notebook's). */
export interface TitleData {
  values: Record<string, TitleValue>;
  shown: Record<string, string>;
}
/** A picked section grid: its kept settings and how many sheets and cells it has. */
export interface GridData extends TitleData {
  group: string;
  params: SectionGridParams;
  sheets: number;
  cells: number;
}
/** A picked stored sheet. */
export interface SheetData extends TitleData {
  id: string;
  name: string;
  paper: string;
  turned: boolean;
}

/** The title block fields a person types (`cave_sheet::title::FIELDS` without the Sheet line, which is the sheet's
 * name), in print order. `linked` ones follow the notebook until typed over; `ribbon` ones show in the ribbon, the
 * rest under the group's All fields…. Checked against the Rust list by tests/properties.check.ts. */
export const TITLE_FIELDS = [
  { id: 'caveName', label: 'Cave name', linked: true, ribbon: true },
  { id: 'location', label: 'Location', linked: false, ribbon: true },
  { id: 'surveyedBy', label: 'Surveyed by', linked: true, ribbon: true },
  { id: 'cartographyBy', label: 'Cartography by', linked: false, ribbon: false },
  { id: 'date', label: 'Date', linked: true, ribbon: true },
  { id: 'surveyMethod', label: 'Survey method', linked: false, ribbon: false },
  { id: 'length', label: 'Surveyed length', linked: true, ribbon: false },
  { id: 'depth', label: 'Vertical extent', linked: true, ribbon: false },
  { id: 'personnel', label: 'Personnel', linked: false, ribbon: false },
  { id: 'surveyCode', label: 'Survey grade', linked: true, ribbon: false },
  { id: 'copyright', label: 'Copyright', linked: false, ribbon: false },
  { id: 'legendNote', label: 'Legend note', linked: false, ribbon: false },
] as const;

/** The eight Shows buttons of a viewframe (decision 15): the walls, the centreline, one per Draw-tab family (keys
 * are `cave_style::TOOL_GROUPS` names), every symbol, and everything else. Each switches VP Show on the default layers
 * of its kinds (`cave_layers::frame_families`, asked at write time, so the list follows the cave). */
export const FAMILIES = [
  { key: 'walls', label: 'Walls', face: 'Walls' },
  { key: 'centreline', label: 'Centreline', face: 'Centre' },
  { key: 'Linework', label: 'Linework', face: 'Lines' },
  { key: 'Passage lines', label: 'Passage lines', face: 'Passage' },
  { key: 'Geology and relief', label: 'Geology and relief', face: 'Geology' },
  { key: 'Annotation', label: 'Annotation', face: 'Notes' },
  { key: 'symbols', label: 'Symbols', face: 'Symbols' },
  { key: 'other', label: 'Other', face: 'Other' },
] as const;

/** A family's state in one frame: shown (none of its kinds hidden), hidden (all), or some of each (`MIXED`). */
export function familyState(hidden: string[], kinds: readonly string[]): Value {
  if (!kinds.length) return true;
  const n = kinds.filter((k) => hidden.includes(k)).length;
  return n === 0 ? true : n === kinds.length ? false : MIXED;
}

/** A frame's hidden kinds with a family shown or hidden; other kinds are left as they are. */
export function withFamily(hidden: string[], kinds: readonly string[], show: boolean): string[] {
  const rest = hidden.filter((k) => !kinds.includes(k));
  return show ? rest : [...rest, ...kinds];
}

/** A scale (feet per inch) as a choice's value: the same scale always gives the same key. */
export const scaleKey = (feetPerInch: number): string => String(Math.round(feetPerInch * 1e6) / 1e6);

/** A scale as people read it on paper: `1:N`. */
export const ratioText = (feetPerInch: number): string => `1:${Math.round(feetPerInch * 12)}`;

/** What a section grid is called: `sections-3` → `Section grid 3`. */
export const gridName = (group: string): string => `Section grid ${group.replace(/^sections-/, '')}`;

/** A viewframe's pick id (`<sheet id>|<frame id>`) as its sheet and frame. */
export function splitFrame(id: string): [string, string] {
  const i = id.indexOf('|');
  return [id.slice(0, i), id.slice(i + 1)];
}

/** The engine call a viewframe's settings write through (lib/engine.ts), and the runs a profile frame may show. */
export interface FrameIO {
  sheetSetFrame(sheet: string, frame: string, e: FrameEdit): string;
  profileRuns?(adjusted: boolean): RunInfo[];
}

/** What a profile frame's `shows` starts with; the run's key follows (cave-sheet's `PROFILE_SHOWS`). */
export const PROFILE_SHOWS = 'profile:';

/** Run choices for a profile frame: each run of the cave (`key · N stations`), plus each held run no longer listed. */
export function runChoices(runs: RunInfo[], held: string[]): [string, string][] {
  const out: [string, string][] = runs.map((r) => [r.key, `${r.name || r.key} · ${r.stations} station${r.stations === 1 ? '' : 's'}`]);
  for (const k of held) if (k && !out.some(([v]) => v === k)) out.push([k, `${k} (not in the cave now)`]);
  return out;
}

const fd = (s: Subject): FrameData => s.data as FrameData;
const isFrame = (s: Subject): boolean => s.type === 'viewframe';
const isCell = (s: Subject): boolean => isFrame(s) && fd(s).frame.shows.startsWith('section:');
const isMapFrame = (s: Subject): boolean => isFrame(s) && !isCell(s);
const isProfileFrame = (s: Subject): boolean => isFrame(s) && fd(s).frame.shows.startsWith(PROFILE_SHOWS);
const runOf = (s: Subject): string => fd(s).frame.shows.slice(PROFILE_SHOWS.length);
const readOnly = () => 'error: this is read only';

/** Scale choices: the listed scales (`[feet per inch, label]`), after any `first`, plus each held scale not listed as
 * "1:N (custom)" (decision 13). */
export function scaleChoices(list: [number, string][], held: number[], first: [string, string][] = []): [string, string][] {
  const out: [string, string][] = [...first, ...list.map(([f, l]): [string, string] => [scaleKey(f), l])];
  for (const f of held) if (!out.some(([k]) => k === scaleKey(f))) out.push([scaleKey(f), `${ratioText(f)} (custom)`]);
  return out;
}

/** What to type for a scale. */
export const SCALE_HELP = 'type a scale like 1:250 or 1" = 20 ft (1:10 to 1:100000)';

/** Where a frame's label sits along the border (the engine's `LABEL_POSITIONS` without `-out`). */
export const LABEL_SPOTS: [string, string][] = [
  ['top-left', 'Top left'],
  ['top-center', 'Top centre'],
  ['top-right', 'Top right'],
  ['bottom-left', 'Bottom left'],
  ['bottom-center', 'Bottom centre'],
  ['bottom-right', 'Bottom right'],
];
/** A frame's stored label place split into its spot and whether it is outside the border. */
export function labelAt(stored: string | undefined): { spot: string; out: boolean } {
  const v = stored ?? '';
  const out = v.endsWith('-out');
  const spot = out ? v.slice(0, -4) : v;
  return { spot: LABEL_SPOTS.some(([k]) => k === spot) ? spot : 'top-left', out };
}
/** The stored value for a spot and side (the default, inside top left, is the engine's `top-left`). */
export const labelAtValue = (spot: string, out: boolean): string => `${spot}${out ? '-out' : ''}`;

/** A viewframe's settings (decisions 2, 11–16): Frame (Scale, 1:N, Twist, Lock, Label), Shows (eight families, each
 * VP Show of its layers in that frame), and for a section cell Lock, LRUD ticks, Station mark and read-only Scale,
 * Twist and Grid. `scales` lists the plot scales in the View tab's units; `layersOf` says which layers a Shows family
 * switches now in a frame whose `shows` is given (a profile frame: the profile's layers; a plan frame: the plan's). */
export function frameProps<S extends Subject>(io: FrameIO, scales: () => [number, string][], layersOf: (family: string, shows: string) => string[]): Prop<S>[] {
  const set = (s: S, e: FrameEdit) => io.sheetSetFrame(fd(s).sheet, fd(s).frame.id, e);
  // a mixed pick: a locked frame keeps its scale and twist (the hint says how many), so the change goes to the rest
  const unlessLocked = (s: S, e: FrameEdit) => (fd(s).frame.locked ? 'ok' : set(s, e));
  const lockedWhy = (s: S) => (fd(s).frame.locked ? 'Locked: unlock to change' : null);
  const lockHint = (subjects: S[]) => {
    const n = subjects.filter((s) => isFrame(s) && fd(s).frame.locked).length;
    return n > 0 && n < subjects.length ? { text: `${n} locked ${n === 1 ? 'frame keeps its' : 'frames keep their'} scale and twist.` } : null;
  };
  const shows = (family: string, label: string, face: string): Prop<S> => ({
    id: `frame.shows.${family}`,
    label,
    face,
    group: 'Shows',
    control: 'toggle',
    look: 'button',
    applies: isMapFrame,
    read: (s) => {
      const v = familyShown(fd(s).frame, layersOf(family, fd(s).frame.shows));
      return v === 'mixed' ? MIXED : v;
    },
    write: (s, v) => {
      const ids = layersOf(family, fd(s).frame.shows);
      return ids.length ? set(s, { layers: vpShowPatch(ids, !!v) }) : 'ok';
    },
  });
  const cellShows = (key: 'lrud' | 'mark', label: string): Prop<S> => ({
    id: `cell.${key}`,
    label,
    group: 'Shows',
    control: 'toggle',
    applies: isCell,
    read: (s) => !fd(s).frame.hidden.includes(key),
    write: (s, v) => set(s, { hidden: withFamily(fd(s).frame.hidden, [key], !!v) }),
  });
  const info = (id: string, label: string, text: (d: FrameData) => string): Prop<S> => ({ id, label, group: 'Info', control: 'info', applies: isCell, read: (s) => text(fd(s)), write: readOnly });
  return [
    {
      id: 'frame.scale',
      label: 'Scale',
      group: 'Frame',
      control: 'select',
      options: (subjects = []) => scaleChoices(scales(), subjects.filter(isMapFrame).map((s) => fd(s).frame.feet_per_inch)),
      applies: isMapFrame,
      disabled: lockedWhy,
      hint: lockHint,
      read: (s) => scaleKey(fd(s).frame.feet_per_inch),
      write: (s, v) => unlessLocked(s, { feet_per_inch: Number(v) }),
    },
    {
      id: 'frame.ratio',
      label: '1:N',
      group: 'Frame',
      control: 'text',
      applies: isMapFrame,
      disabled: lockedWhy,
      read: (s) => ratioText(fd(s).frame.feet_per_inch),
      write: (s, v) => {
        const fpi = parseScale(String(v ?? ''));
        return fpi === null ? `error: ${SCALE_HELP}` : unlessLocked(s, { feet_per_inch: fpi });
      },
    },
    { id: 'frame.twist', label: 'Twist', group: 'Frame', control: 'angle', applies: isMapFrame, disabled: lockedWhy, read: (s) => fd(s).frame.twist, write: (s, v) => unlessLocked(s, { twist: v === null ? 0 : Number(v) }) },
    { id: 'frame.locked', label: 'Lock', group: 'Frame', control: 'toggle', look: 'button', face: 'lock', applies: isFrame, read: (s) => fd(s).frame.locked, write: (s, v) => set(s, { locked: !!v }) },
    { id: 'frame.label', label: 'Label', group: 'Frame', control: 'text', one: true, applies: isMapFrame, read: (s) => fd(s).frame.label, write: (s, v) => set(s, { label: String(v ?? '') }) },
    {
      id: 'frame.labelSpot',
      label: 'Label at',
      group: 'Frame',
      control: 'select',
      options: () => LABEL_SPOTS,
      applies: isMapFrame,
      read: (s) => labelAt(fd(s).frame.label_at).spot,
      write: (s, v) => set(s, { label_at: labelAtValue(String(v), labelAt(fd(s).frame.label_at).out) }),
    },
    {
      id: 'frame.labelOut',
      label: 'Label side',
      group: 'Frame',
      control: 'select',
      look: 'segmented',
      options: () => [['in', 'Inside'], ['out', 'Outside']],
      applies: isMapFrame,
      read: (s) => (labelAt(fd(s).frame.label_at).out ? 'out' : 'in'),
      write: (s, v) => set(s, { label_at: labelAtValue(labelAt(fd(s).frame.label_at).spot, v === 'out') }),
    },
    {
      // the run a profile frame shows; the engine centres the frame on the new run's band
      id: 'frame.run',
      label: 'Profile',
      group: 'Frame',
      control: 'select',
      options: (subjects = []) => runChoices(io.profileRuns?.(true) ?? [], subjects.filter(isProfileFrame).map(runOf)),
      applies: isProfileFrame,
      read: (s) => runOf(s),
      write: (s, v) => (String(v ?? '').trim() ? set(s, { run: String(v) }) : 'error: choose a run'),
    },
    ...FAMILIES.map((f) => shows(f.key, f.label, f.face)),
    cellShows('lrud', 'LRUD ticks'),
    cellShows('mark', 'Station mark'),
    info('cell.scale', 'Scale', (d) => ratioText(d.frame.feet_per_inch)),
    info('cell.twist', 'Twist', (d) => `${Math.round(d.frame.twist)}°`),
    info('cell.grid', 'Grid', (d) => gridName(d.group)),
  ];
}

/** The engine call a grid's settings write through: lays the grid out again; `ok` or `error: ...`. */
export interface GridIO {
  sheetGridSet(group: string, patch: GridPatch): string;
}

const gd = (s: Subject): GridData => s.data as GridData;
const isGrid = (s: Subject): boolean => s.type === 'sectiongrid';
const MODES: [string, string][] = [['all', 'All sketched'], ['trip', 'By trip'], ['pick', 'Picked']];

/** A section grid's settings (decisions 3, 18, 19): Which and Trip, Paper, Scale (0 best fit) and Portrait, and what
 * each cell shows. `trips` lists the cave's trips; `shown` the stations a grid shows now (Picked starts from them). */
export function gridProps<S extends Subject>(io: GridIO, papers: () => string[], scales: () => [number, string][], trips: () => [string, string][], shown: (group: string) => string[]): Prop<S>[] {
  const set = (s: S, patch: GridPatch) => io.sheetGridSet(gd(s).group, patch);
  const extra = (key: string, label: string): Prop<S> => ({
    id: `grid.show.${key}`,
    label,
    group: 'Shows',
    control: 'toggle',
    applies: isGrid,
    read: (s) => !gd(s).params.hidden.includes(key),
    write: (s, v) => set(s, { hidden: withFamily(gd(s).params.hidden, [key], !!v) }),
  });
  return [
    {
      id: 'grid.mode',
      label: 'Which',
      group: 'Sections',
      control: 'select',
      look: 'segmented',
      options: () => MODES,
      applies: isGrid,
      read: (s) => gd(s).params.mode,
      write: (s, v) => {
        const p = gd(s).params;
        if (v === 'trip') return set(s, { mode: 'trip', trip: p.trip || trips()[0]?.[0] || '' });
        if (v === 'pick') return set(s, { mode: 'pick', stations: p.mode === 'pick' ? p.stations : shown(gd(s).group) });
        return set(s, { mode: 'all' });
      },
    },
    { id: 'grid.trip', label: 'Trip', group: 'Sections', control: 'select', options: () => trips(), applies: isGrid, disabled: (s) => (gd(s).params.mode === 'trip' ? null : 'Choose By trip first'), read: (s) => gd(s).params.trip, write: (s, v) => set(s, { trip: String(v ?? '') }) },
    { id: 'grid.paper', label: 'Paper', group: 'Paper', control: 'select', options: () => papers().map((p): [string, string] => [p, p]), applies: isGrid, read: (s) => gd(s).params.paper, write: (s, v) => set(s, { paper: String(v) }) },
    {
      id: 'grid.scale',
      label: 'Scale',
      group: 'Paper',
      control: 'select',
      options: (subjects = []) => scaleChoices(scales(), subjects.filter(isGrid).map((s) => gd(s).params.feet_per_inch).filter((f) => f > 0), [['0', 'Best fit']]),
      applies: isGrid,
      read: (s) => (gd(s).params.feet_per_inch > 0 ? scaleKey(gd(s).params.feet_per_inch) : '0'),
      write: (s, v) => set(s, { feet_per_inch: Number(v) }),
    },
    { id: 'grid.turned', label: 'Portrait', group: 'Paper', control: 'toggle', applies: isGrid, read: (s) => gd(s).params.turned, write: (s, v) => set(s, { turned: !!v }) },
    extra('label', 'Label'),
    extra('lrud', 'LRUD ticks'),
    extra('mark', 'Station mark'),
    extra('border', 'Border'),
    { id: 'grid.title', label: 'Title block', group: 'Shows', control: 'toggle', applies: isGrid, read: (s) => gd(s).params.title, write: (s, v) => set(s, { title: !!v }) },
  ];
}

/** The engine calls the title words write through: one field per write, '' follows the notebook again. */
export interface TitleIO {
  sheetSetTitle(sheet: string, field: string, text: string): string;
  sheetGridSetTitle(group: string, field: string, text: string): string;
}

/** A title field's typed words, or '' when it follows the notebook (or is not typed). */
export const titleText = (d: TitleData, field: string): string => (d.values[field]?.link === 'manual' ? d.values[field].text : '');

/** The title block's words, ONE property per field for sheets and grids (decision 20). A linked field following the
 * notebook reads '' and shows the notebook's words as its placeholder. A grid's write goes to the grid (all its
 * sheets and its kept settings); a sheet's to that sheet. */
export function titleProps<S extends Subject>(io: TitleIO): Prop<S>[] {
  const td = (s: S) => s.data as TitleData;
  return TITLE_FIELDS.map(
    (f): Prop<S> => ({
      id: `title.${f.id}`,
      label: f.label,
      group: 'Title block',
      control: 'text',
      ...(f.ribbon ? {} : { more: true as const }),
      applies: (s) => s.type === 'sheet' || s.type === 'sectiongrid',
      read: (s) => titleText(td(s), f.id),
      placeholder: (subjects) => {
        if (!f.linked || !subjects.length) return '';
        const words = subjects.map((s) => (td(s).values[f.id]?.link === 'manual' ? null : (td(s).shown[f.id] ?? '')));
        return words.every((w) => w !== null && w === words[0]) ? (words[0] ?? '') : '';
      },
      write: (s, v) => {
        const text = String(v ?? '').trim();
        return s.type === 'sheet' ? io.sheetSetTitle(s.id, f.id, text) : io.sheetGridSetTitle(s.id, f.id, text);
      },
    }),
  );
}

/** The engine call a sheet's settings write through (a taken or empty name is refused in words). */
export interface SheetIO {
  sheetSet(sheet: string, e: SheetEdit): string;
}

/** A stored sheet's settings (decisions 4, 21, 22): Name (one sheet at a time), Paper, Portrait. The
 * title block, scale bar and north arrow always sit over the map, so there is no band to turn on or off. */
export function sheetProps<S extends Subject>(io: SheetIO, papers: () => string[]): Prop<S>[] {
  const sd = (s: S) => s.data as SheetData;
  const isSheet = (s: S) => s.type === 'sheet';
  const set = (s: S, e: SheetEdit) => io.sheetSet(sd(s).id, e);
  return [
    { id: 'sheet.name', label: 'Name', group: 'Name', control: 'text', one: true, applies: isSheet, read: (s) => sd(s).name, write: (s, v) => set(s, { name: String(v ?? '') }) },
    { id: 'sheet.paper', label: 'Paper', group: 'Paper', control: 'select', options: () => papers().map((p): [string, string] => [p, p]), applies: isSheet, read: (s) => sd(s).paper, write: (s, v) => set(s, { paper: String(v) }) },
    { id: 'sheet.turned', label: 'Portrait', group: 'Paper', control: 'toggle', applies: isSheet, read: (s) => sd(s).turned, write: (s, v) => set(s, { turned: !!v }) },
  ];
}
