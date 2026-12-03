// The section grid being worked on: which group of sheets, whether stations are being picked, and the
// actions the ribbon tab and the Sheet panel share. The grid itself lives in the cave (sheetgen:<group>).
import { cave, changed, setPick, clearPick } from './cave.svelte';
import { engine, type SectionGridParams, type SectionGridResult } from './engine';

/** The grid picked in the Sheet panel ('' when none), whether map clicks pick stations for it, and a grid the ribbon asked the panel to show. */
export const grid = $state({ group: '', picking: false, show: '' });

/** The stored settings of a section grid, or null. */
export function gridParams(group: string): SectionGridParams | null {
  if (!group) return null;
  const p = engine.sheetGenParams(group) as unknown as SectionGridParams | null;
  return p && p.kind === 'sections' ? p : null;
}

/** True when a sheet belongs to a section grid. */
export function isSectionGroup(group: string | undefined): boolean {
  return !!group && gridParams(group) !== null;
}

/** The station ids the grid's sheets show now, in sheet order. */
export function shownStations(group: string): string[] {
  return engine
    .sheetsList()
    .filter((s) => s.auto?.group === group)
    .flatMap((s) => s.frames.filter((f) => f.shows.startsWith('section:')).map((f) => f.shows.slice('section:'.length)));
}

/** Changes the grid's settings and lays it out again (one undoable edit). Returns what happened or an error. */
export function regrid(group: string, change: (p: SectionGridParams) => void): SectionGridResult | string {
  const p = gridParams(group);
  if (!p) return 'error: no such section grid';
  change(p);
  const r = engine.sheetGenerateSections(p);
  if (typeof r === 'string') engine.log('warn', 'sheet', r);
  else if (r.too_big) engine.log('warn', 'sheet', 'A section is bigger than the paper at this scale: pick a smaller scale or a bigger paper.');
  changed();
  return r;
}

/** Switches the grid to picking stations, starting from the stations it shows now. */
export function startPicking(p: SectionGridParams, group: string) {
  if (p.mode !== 'pick') {
    p.stations = shownStations(group);
    p.mode = 'pick';
  }
}

/** A new grid of every sketched station; returns its group id, or an error. */
export function newSectionGrid(paper: string, metric: boolean): string {
  const taken = new Set(engine.sheetsList().map((s) => s.auto?.group ?? ''));
  let n = 1;
  while (taken.has(`sections-${n}`) || gridParams(`sections-${n}`)) n++;
  const group = `sections-${n}`;
  const r = engine.sheetGenerateSections({ kind: 'sections', group, paper, turned: false, feet_per_inch: 0, metric, mode: 'all', trip: '', stations: [], hidden: [], title: true, values: {} });
  if (typeof r === 'string') return r;
  if (r.sections === 0) engine.log('info', 'sheet', 'No station has a section sketch yet: pick stations with Pick, or sketch in the Cross Section panel.');
  changed();
  return group;
}

/** Puts a station in the picked list or takes it out (mode becomes Pick). */
export function toggleStation(group: string, station: string) {
  regrid(group, (p) => {
    startPicking(p, group);
    p.stations = p.stations.includes(station) ? p.stations.filter((s) => s !== station) : [...p.stations, station];
  });
}

/** Shows the grid's tab. */
export function openGrid(group: string) {
  grid.group = group;
  setPick('sectiongrid', group);
}

/** Ends work on the grid (Done, Escape). */
export function doneGrid() {
  grid.picking = false;
  grid.group = '';
  grid.show = '';
  if (cave.pick.kind === 'sectiongrid') clearPick();
}
