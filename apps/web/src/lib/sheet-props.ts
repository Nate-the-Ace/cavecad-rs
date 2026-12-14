// The settings of viewframes, section grids and stored sheets as registry properties (spec
// 2026-12-14-sheets-frames-registry). This file holds what a subject of each kind carries and the helpers the
// properties share; the properties themselves are added beside them (frameProps, gridProps, sheetProps, titleProps).
// Engine-free (the engine comes in as small IO interfaces), so the rules are checked in Node.
import { MIXED, type Value } from './properties.ts';
import type { SectionGridParams, TitleValue } from './engine';

/** A picked viewframe: which sheet it is on, that sheet's name and grid (a section cell's), and the frame as stored. */
export interface FrameData {
  sheet: string;
  sheetName: string;
  /** The section grid that made the sheet, or ''. */
  group: string;
  frame: { id: string; feet_per_inch: number; twist: number; locked: boolean; hidden: string[]; label: string; shows: string };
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
  band: boolean;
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
 * are `cave_style::TOOL_GROUPS` names), every symbol, and everything else. Which kinds each holds is asked at write
 * time, so the list follows the cave. */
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
