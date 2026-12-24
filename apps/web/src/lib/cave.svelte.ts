// State every panel shares about the open cave. The cave itself lives in the Rust engine; this
// only says "it changed, look again" so panels refresh together.

import { untrack } from 'svelte';
import { installHandInk } from './hand-ink-option';
import { installLayerLooksSwitch } from './ink';
import { HALO_DEFAULT, deviceHalo, type HaloData } from './halo-props';
import type { Units } from './units';
import { engine } from './engine';
import { OWN_KINDS, toggledPicks } from './pick-run';

const UNITS_KEY = 'cavecad.units';

function savedUnits(): Units {
  try {
    return localStorage.getItem(UNITS_KEY) === 'imperial' ? 'imperial' : 'metric';
  } catch {
    return 'metric';
  }
}

const OPTIONS_KEY = 'cavecad.options';

function savedOptions(): Record<string, number | boolean | string> {
  try {
    const raw = JSON.parse(localStorage.getItem(OPTIONS_KEY) ?? 'null');
    if (raw && typeof raw === 'object') return raw;
  } catch {
    // nothing saved
  }
  return {};
}

export const SECTIONS_KEY = 'cavecad.sections';

function savedSections(): { map: boolean; profile: boolean; profileSketches: boolean; planSketches: boolean } {
  try {
    const raw = JSON.parse(localStorage.getItem(SECTIONS_KEY) ?? 'null');
    if (raw) return { map: raw.map !== false, profile: raw.profile !== false, profileSketches: raw.profileSketches !== false, planSketches: raw.planSketches !== false };
  } catch {
    // nothing saved
  }
  return { map: true, profile: true, profileSketches: true, planSketches: true };
}

/** What can be picked in a view to get a tab of its own in the ribbon (see `inspectors.ts`). */
/** `sheetlines`: lines, symbols and words picked on a sheet in the Sheet panel (one pick whose id is the sheet; which lines
 *  is `lib/sheet-pick.svelte.ts`). */
export type PickKind = '' | 'station' | 'leg' | 'splay' | 'halo' | 'viewframe' | 'scan' | 'sectiongrid' | 'photo' | 'voice' | 'measure' | 'trip' | 'member' | 'scanpage' | 'sheet' | 'sheetlines' | 'layer';

/** Picks a thing (a tool and a selected line are put down: one thing is picked at a time). */
export function setPick(kind: PickKind, id: string) {
  cave.pick = { kind, id: kind ? id : '' };
  cave.picks = kind ? [{ kind, id }] : [];
  if (kind) cave.selected = '';
}

/**
 * Adds a thing to what is picked (or takes it out again): a station, leg, splay, placed scan, photo, voice note or measurement keeps lines
 * already selected (a touch screen builds a multiple selection by tapping); a trip, member, scan page, viewframe, section grid or sheet
 * joins only others of its kind. A halo is always picked alone.
 */
export function togglePick(kind: PickKind, id: string) {
  if (!kind) return setPick('', '');
  const next = toggledPicks(cave.picks, kind, id) as { kind: PickKind; id: string }[] | null;
  if (!next) return setPick(kind, id);
  // a trip, member, scan page, viewframe, grid or sheet is picked only among its own kind: lines selected go too (lib/pick-run.ts)
  if (OWN_KINDS.includes(kind)) cave.selected = '';
  cave.picks = next;
  cave.pick = next[0] ? { ...next[0] } : { kind: '', id: '' };
}

/** Adds a station, leg, splay or placed scan to what is picked (already in: stays in). A halo is picked alone. */
export function addPick(kind: PickKind, id: string) {
  if (!kind) return;
  if (cave.picks.some((p) => p.kind === kind && p.id === id)) return;
  togglePick(kind, id);
}

/** Takes a station, leg, splay or placed scan out of what is picked. */
export function dropPick(kind: PickKind, id: string) {
  if (cave.picks.some((p) => p.kind === kind && p.id === id)) togglePick(kind, id);
}

/** Picks several things at once (a run picked in a list); the first is `pick`. Lines selected are let go. */
export function setPicks(list: { kind: PickKind; id: string }[]) {
  cave.picks = list.map((p) => ({ ...p }));
  cave.pick = list[0] ? { ...list[0] } : { kind: '', id: '' };
  if (list.length) cave.selected = '';
}

/** Drawn things held for a move while layer rows are picked (lib/layers.svelte.ts `pickLayers`): picking a layer lets go
 *  of the selected lines, so they are kept here, with the panel they were picked in and the cave they belong to. */
export const heldForMove = $state({ ids: [] as string[], scope: 'map', cave: '' });

/** Lets go of whatever is picked (and of the drawn things held for a move). */
export function clearPick() {
  cave.pick = { kind: '', id: '' };
  cave.picks = [];
  heldForMove.ids = [];
}

const COMPACT_KEY = 'cavecad.ribbon.compact';

function savedCompact(): boolean {
  try {
    return localStorage.getItem(COMPACT_KEY) === '1';
  } catch {
    return false;
  }
}

/** Sets whether the ribbon folds every group into a dropdown (remembered on this machine). */
export function setCompactRibbon(on: boolean) {
  cave.compactRibbon = on;
  try {
    localStorage.setItem(COMPACT_KEY, on ? '1' : '0');
  } catch {
    // not remembered
  }
}

export const cave = $state({
  /** The ribbon folds every group into a dropdown, whatever the width. */
  compactRibbon: savedCompact(),
  /** Settings of running commands (curve detail, pen pressure, ...), remembered on this machine. */
  options: savedOptions() as Record<string, number | boolean | string>,
  /** The drawing tool picked on the Draw tab (a palette type such as `wall`), or empty. While one is
   *  picked, drawing in any view makes linework of that type in that view. */
  tool: '',
  /** The survey thing picked for its tab in the ribbon: a station, a leg or a splay (`kind`), by id. */
  pick: { kind: '' as PickKind, id: '' },
  /** Everything picked from the survey (stations, legs, splays), the first being `pick`: a touch screen picks several at once. */
  picks: [] as { kind: PickKind; id: string }[],
  /** The line (a feature id) selected for editing, or empty. Its fit points show as handles in the view it was drawn in. */
  selected: '',
  /** More lines selected with it (a multiple selection), valid only while `selected` is still `alsoOf`. */
  also: [] as string[],
  alsoOf: '',
  /** A leader waiting to gain or lose an arrow at the next press in a view (`add` touches the pressed spot, `remove` takes the arrow pressed on). */
  arrowOp: { id: '', op: '' as '' | 'add' | 'remove' },
  /** Whether cross-section sketches are drawn beside their stations, per view, and whether profile
   *  sketches are drawn along their runs on the map (view settings). */
  showSections: savedSections(),
  /** What lengths are shown in (the cave itself is always metres). Metric unless changed. */
  units: savedUnits(),
  /** Bumps whenever a cave is opened or edited. Panels re-read when it changes. */
  version: 0,
  /** Show least-squares adjusted positions (a setting, `adjusted`, that follows the account). */
  adjusted: savedOptions().adjusted !== false,
  /** Bumps when a whole cave is opened from a file, so the canvas re-reads and re-frames. */
  opened: 0,
  /** Name of the file the cave came from or will be saved to. */
  fileName: 'cave.dxf',
  /** The station (id) the Cross Section panel is showing; empty until one is picked. */
  station: '',
  /** The run the Profile panel is showing. */
  run: '',
  /** The New cave dialog is open. */
  newDialog: false,
  /** A command is waiting for its objects (lib/pending.svelte.ts): a plain click adds to the selection instead of replacing it, and a click on nothing keeps it. */
  gathering: false,
  /** A cave is open (false on a clean slate, before one is chosen from the Cave Shelf). */
  hasCave: false,
  /** The open cave's name, for the title of the map. */
  name: '',
  /** A station a new trip should start from (picked on the Cave Shelf), used once by the Notebook. */
  tripFrom: '',
  /** The trip (id) the Notebook and the Scans panel are both on, so a page and its scans stay together. */
  trip: '',
  /** A request to bring the Map to a station (from the Stations panel). */
  focus: { id: '', seq: 0 },
  /** A request to fit the selected line again at another curve detail; the panel that holds the line does it. */
  refit: { id: '', detail: 5, seq: 0 },
});

/** Option key the device kept for a type it hid (before layers). No longer written: what shows is the cave's layers
 *  and trips (lib/layers.svelte.ts); the old values stay for the once-only adoption into the cave (layers Task 11). */
export const HIDE = 'hide.';
/** The types this device hid before layers (`hide.<type>` options), for the adoption. */
export const hiddenFromOptions = (o: Record<string, unknown>): string[] =>
  Object.entries(o)
    .filter(([k, v]) => k.startsWith(HIDE) && v === true)
    .map(([k]) => k.slice(HIDE.length))
    .sort();

/** The working views' transient, never-stored filter: the trips the survey timeline holds back for a moment. Show and
 *  Lock themselves are the cave's layers and trips; this only ever adds hides on top, and is cleared when the timeline
 *  closes and when another cave opens. */
export const filter = $state({ hiddenTrips: [] as string[] });

/** Holds back trips `ids` in the working views for now (nothing is written to the cave); `[]` shows them again. */
export function setViewTrips(ids: string[]): void {
  if (ids.length === filter.hiddenTrips.length && ids.every((t, i) => t === filter.hiddenTrips[i])) return;
  filter.hiddenTrips = [...ids];
  changed();
}

/** Keeps Adjusted as a setting whenever it changes, from any control. */
$effect.root(() => {
  $effect(() => {
    const adjusted = cave.adjusted;
    untrack(() => {
      if (option('adjusted', true) !== adjusted) setOption('adjusted', adjusted);
    });
  });
});

/** Puts the Show menu's settings back on screen after they changed elsewhere (another device, through the account). */
export function reloadViewPrefs(): void {
  cave.adjusted = cave.options.adjusted !== false;
}

/** The working views' filter in the shape the engine's doors read (merged there with the cave's own Show). */
export function wireFilter(): string {
  return filter.hiddenTrips.length ? JSON.stringify({ hidden_trips: filter.hiddenTrips }) : '{}';
}

/** Puts the kept sketch switches on screen (the account sent newer ones). */
export function reloadShowSections() {
  Object.assign(cave.showSections, savedSections());
}

/** Shows or hides sketches in a view (cross sections, profile sketches in 3D, the Map's own plan sketches), remembered on this machine. */
export function setShowSections(view: 'map' | 'profile' | 'profileSketches' | 'planSketches', on: boolean) {
  cave.showSections[view] = on;
  try {
    localStorage.setItem(SECTIONS_KEY, JSON.stringify($state.snapshot(cave.showSections)));
  } catch {
    // private window
  }
}

/** Switches the display units and remembers the choice on this machine. */
export function setUnits(u: Units) {
  cave.units = u;
  try {
    localStorage.setItem(UNITS_KEY, u);
  } catch {
    // private window: the choice just lasts until the page closes
  }
}

/** Options whose value is a choice from a fixed list, written as a word: kept (and synced) like the others. */
const CHOICES = new Set(['passage3d', 'color3d']);

/** Changes one option of the running command and remembers it. */
export function setOption(id: string, value: number | boolean | string) {
  cave.options[id] = value;
  try {
    // Words (a label to put on each symbol) last only until the page closes: a forgotten one would
    // quietly go on every symbol placed tomorrow.
    const keep = Object.fromEntries(Object.entries($state.snapshot(cave.options)).filter(([k, v]) => typeof v !== 'string' || CHOICES.has(k)));
    localStorage.setItem(OPTIONS_KEY, JSON.stringify(keep));
  } catch {
    // private window
  }
}

/** The current value of an option (its default until changed). */
export function option<T extends number | boolean | string>(id: string, fallback: T): T {
  const v = cave.options[id];
  return (typeof v === typeof fallback ? v : fallback) as T;
}

/** The rock halo, kept in the cave (spec 2026-12-14-sheets-frames-registry decision 25): the same on every device.
 * Reactive: read again whenever the cave changes. */
export function haloNow(): HaloData {
  void cave.version;
  try {
    return engine.halo();
  } catch {
    return HALO_DEFAULT; // the engine is not loaded yet
  }
}
/** Whether the halo is drawn, how far it reaches (metres) and how it fades. */
export const haloOn = () => haloNow().show;
export const haloReach = () => haloNow().reach;
export const haloFade = () => haloNow().fade;

// Once per cave opened (decision 26): a cave with none of the halo's settings takes this device's old halo, when it
// differs from the defaults and the cave can be edited. It goes on no undo history; the device's own keys stay (other
// caves may still need them). A refused copy (a read-only cave) is tried again after the next change.
let haloCopiedFor = -1;
function copyDeviceHalo() {
  let serial: number;
  try {
    serial = engine.docSerial();
  } catch {
    return; // no engine yet
  }
  if (serial === haloCopiedFor) return;
  const mine = deviceHalo(cave.options);
  if (!mine) {
    haloCopiedFor = serial;
    return;
  }
  const r = engine.haloAdopt(mine);
  if (r.startsWith('error')) return;
  haloCopiedFor = serial;
  changed();
}
$effect.root(() => {
  $effect(() => {
    void cave.version;
    untrack(copyDeviceHalo);
  });
});

// Once per cave opened (layers spec C1): a cave in which no layer or trip has had its Show set takes the types this
// device hid before layers (`hide.<type>`) as Show off on their layers; the engine checks the guard, so a cave with any
// Show switch already is left alone. On no undo history; never on a read-only cave (refused there, and tried again after
// the next change). Old trip hides were never stored (they lasted only while a cave was open), so there are none to
// bring; the survey timeline's held-back trips (`filter.hiddenTrips`) are a view, never adopted.
let layersAdoptedFor = -1;
function adoptDeviceHides() {
  let serial: number;
  try {
    serial = engine.docSerial();
  } catch {
    return; // no engine yet
  }
  if (serial === layersAdoptedFor) return;
  const types = hiddenFromOptions(cave.options);
  if (!types.length) {
    layersAdoptedFor = serial;
    return;
  }
  const before = engine.revision();
  const r = engine.layersAdopt({ types });
  if (r.startsWith('error')) return;
  layersAdoptedFor = serial;
  if (engine.revision() !== before) changed();
}
$effect.root(() => {
  $effect(() => {
    void cave.version;
    untrack(adoptDeviceHides);
  });
});

/** Picks a drawing tool; picking the one already active puts it down. */
/** The style a new stroke of the armed tool starts with: `pat:Name` for a fill of the caver's own, else none. */
export function toolStyle(): string {
  const name = String(cave.options.customFill ?? '');
  return cave.tool === 'fill-custom' && name ? `pat:${name}` : '';
}

/**
 * Arms a drawing tool (a line type, a symbol, the Eraser, Trim), or puts it down with `''`. Arming one drops what was
 * selected or picked: no drawing tool acts on the selection, and a selection left behind stays lit while drawing and
 * comes back with its settings when the tool is put down. Commands that do act on the selection (Copy, Station swap,
 * Flip side, Delete) are not tools and keep it.
 */
export function armTool(key: string) {
  // a shortcut's Layer holds only for the tool it armed (lib/run-function.ts sets it again after arming)
  drawPreset.tool = '';
  drawPreset.layer = '';
  if (key && key !== cave.tool) {
    selectIds([]);
    setPick('', '');
  }
  cave.tool = key;
}

/** A shortcut's Layer and the tool it armed (spec 2026-12-23-layers-design): what that tool draws goes on that layer
 *  (`engine.ts` `onDrawLayer`). Arming any tool clears it. */
export const drawPreset = { tool: '', layer: '' };

/** The ribbon's tool buttons: pressing the armed one again puts it down. */
export function setTool(key: string) {
  armTool(cave.tool === key ? '' : key);
}

/** The cave's revision at the last open or save: what "nothing unsaved" means. */
let savedRevision = 0;

/** Says the cave on screen is the one just opened, loaded or saved: nothing is unsaved now. `at` is the revision
 *  that was written, when the write took time (an edit made meanwhile stays unsaved). */
export function markSaved(at?: number) {
  try {
    savedRevision = at ?? engine.revision();
  } catch {
    savedRevision = 0; // the engine is not loaded yet
  }
  cave.version += 1; // whatever shows "unsaved" re-reads
}

/** Says the cave on screen has never been saved (a cave just started): it counts as unsaved from the first moment. */
export function markUnsaved() {
  savedRevision = -1;
  cave.version += 1;
}

/** True when the cave has changed since it was last opened or saved. Reads `cave.version`, so it is reactive. */
export function unsaved(): boolean {
  void cave.version;
  try {
    return engine.revision() !== savedRevision;
  } catch {
    return false;
  }
}

/** Asks the Map to centre on a station. */
export function focusStation(id: string) {
  cave.focus = { id, seq: cave.focus.seq + 1 };
}

/** Asks for a drawn line to be fitted again at another curve detail (1 loose to 10 close). */
export function requestRefit(id: string, detail: number) {
  cave.refit = { id, detail, seq: cave.refit.seq + 1 };
}

export function changed() {
  cave.version += 1;
}

// Dev-only handle for tests and debugging in the browser console.
if (import.meta.env.DEV) (window as unknown as { __cave: unknown }).__cave = { cave, changed };

/** Every selected line (feature id), the first being `cave.selected`. Empty when nothing is selected. */
export function selectedIds(): string[] {
  if (!cave.selected) return [];
  return cave.alsoOf === cave.selected ? [cave.selected, ...cave.also.filter((i) => i !== cave.selected)] : [cave.selected];
}

/** Selects exactly these lines (none clears the selection). */
export function selectIds(ids: string[]) {
  const unique = [...new Set(ids.filter(Boolean))];
  cave.selected = unique[0] ?? '';
  cave.alsoOf = cave.selected;
  cave.also = unique.slice(1);
}

/** A plain click while a command is gathering its objects: the line joins the selection; a click on nothing changes nothing. */
export function gatherSelected(id: string) {
  gatherAdded = id && !selectedIds().includes(id) ? id : '';
  if (gatherAdded) selectIds([...selectedIds(), id]);
}

/** The line the last gathering click added ('' when it added none): what the selection cycling list may swap for another under the click. */
let gatherAdded = '';
export const lastGathered = (): string => gatherAdded;

/** Adds a line to the selection, or takes it out if it is already in. */
export function toggleSelected(id: string) {
  const now = selectedIds();
  selectIds(now.includes(id) ? now.filter((i) => i !== id) : [...now, id]);
}

// Ink style: the drawing code asks through `hand-ink-option` (it cannot import this module).
installHandInk(() => option('handInk', false));
installLayerLooksSwitch(() => option('layerLooks', false));
