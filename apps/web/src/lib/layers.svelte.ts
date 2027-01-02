// The Layers panel's shared state and its edits (spec 2026-12-23-layers-design, "Web"): what the panel, its tab, the
// Home tab's Layers group, Freeze and the phone's Map menu read and write. The rules are in crates/cave-layers; the
// display logic in layers-view.ts. Every edit is one step in the `layers` history (a move: in the panel of the pick;
// a viewframe override: in `sheets`), and bumps `cave.version` so every panel reads the cave again.
import { deliverExport, openPicker } from './deliver-file';
import { cave, changed, clearPick, filter, heldForMove, selectedIds, selectIds, setPicks } from './cave.svelte';
import { engine, type LayerGroupRow, type LayerPart, type LayerRow, type LayerStateRow, type Scope, type Viewframe } from './engine';
import type { FrameLayer } from './frame-layers';
import type { FrameState, LayerRow as ViewRow, TripRow } from './layers-view';
import { vf } from './viewframe.svelte';

/** Which layers the table lists (the Layers tab's Filter group). */
export type ListFilter = 'all' | 'overrides' | 'hidden' | 'locked' | 'noplot';

/** The panel's own view state: the filter box, the list filter, the folded groups, the chosen state. The picked rows are
 *  the app's pick (`pickedLayerIds`): a layer is a registry subject, so the ribbon's pick tab edits it. */
export const layersUi = $state({
  text: '',
  list: 'all' as ListFilter,
  collapsed: [] as string[],
  state: '',
  /** The layer or group whose name is being typed in the table ('' none). */
  rename: '',
});

/** Everything the panel shows, read from the cave at once. */
export interface LayersData {
  rows: LayerRow[];
  groups: LayerGroupRow[];
  states: LayerStateRow[];
  trips: TripRow[];
}

const EMPTY: LayersData = { rows: [], groups: [], states: [], trips: [] };

/** `read()` the first time it is asked for, then that answer (an engine read only a consumer that needs it pays for). */
function lazy<T>(read: () => T, empty: T): () => T {
  let v: { value: T } | null = null;
  return () => {
    if (!v) {
      try {
        v = { value: read() };
      } catch {
        v = { value: empty };
      }
    }
    return v.value;
  };
}

/**
 * Reads the layers from the open cave; the groups, states and trips (with the layers each has things on, one engine
 * read for all of them) only when something asks for them.
 */
export function readLayers(): LayersData {
  let rows: LayerRow[];
  try {
    rows = engine.layersList();
  } catch {
    return EMPTY; // the engine is not loaded yet, or no cave is open
  }
  const groups = lazy(() => engine.layerGroups(), []);
  const states = lazy(() => engine.layerStates(), []);
  const trips = lazy((): TripRow[] => engine.layersTrips().map((t) => ({ id: t.id, name: t.name || 'Unnamed trip', date: t.date, show: t.show, lock: t.lock, plot: t.plot, layers: t.layers })), []);
  return {
    rows,
    get groups() {
      return groups();
    },
    get states() {
      return states();
    },
    get trips() {
      return trips();
    },
  };
}

let cached: { v: number; serial: string; data: LayersData } | null = null;

/** [`readLayers`], read once per change of the cave (call it inside `$derived`: it depends on `cave.version`). */
export function layersData(): LayersData {
  const v = cave.version;
  let serial = '';
  try {
    serial = `${engine.docSerial()}:${engine.revision()}`;
  } catch {
    return EMPTY;
  }
  if (cached && cached.v === v && cached.serial === serial) return cached.data;
  const data = readLayers();
  cached = { v, serial, data };
  return data;
}

/** The engine's rows in the shape the display logic takes. */
export function viewRows(rows: LayerRow[]): ViewRow[] {
  return rows.map((r) => ({
    id: r.id, name: r.name, full: r.full, plane: r.plane, own: r.own, count: r.count, show: r.show, lock: r.lock, plot: r.plot, groups: r.groups,
    color: r.look?.color ?? '', weight: r.look?.mm ?? null, linetype: r.look?.linetype ?? '', opacity: r.look?.opacity ?? 1,
    kinds: r.kind ? [r.kind] : [],
  }));
}

/** The viewframe active in the Sheet panel (picked on a stored sheet), with its stored settings, or null. */
type ActiveFrame = { sheet: string; frame: string; def: Viewframe; name: string };

/** [`readFrame`], shared by every reader and read again when the sheet, the frame or the cave changes: a frame or sheet
 *  deleted or undone goes at once (the Layers tab's Viewframe group, the panel's VP columns). */
const frameNow = $derived.by((): ActiveFrame | null => {
  void cave.version;
  void vf.sheet;
  void vf.frame;
  return readFrame();
});

/** The viewframe active in the Sheet panel, with its stored settings, or null (reactive: see `frameNow`). */
export function activeFrame(): ActiveFrame | null {
  return frameNow;
}

function readFrame(): ActiveFrame | null {
  if (!vf.sheet || !vf.frame) return null;
  try {
    const s = engine.sheetsList().find((d) => d.id === vf.sheet);
    const f = s?.frames.find((q) => q.id === vf.frame);
    return s && f ? { sheet: s.id, frame: f.id, def: f, name: `${s.name} › ${f.label || 'Viewframe'}` } : null;
  } catch {
    return null;
  }
}

/** A frame's layer settings as the display logic reads them. */
export function frameState(def: Viewframe | undefined): FrameState | null {
  if (!def) return null;
  const vpHidden = new Set<string>();
  const vpOverrides: FrameState['vpOverrides'] = {};
  for (const [id, l] of Object.entries(def.layers ?? {})) {
    if (l.show === false) vpHidden.add(id);
    const o: FrameState['vpOverrides'][string] = {};
    if (l.color !== undefined) o.color = l.color;
    if (l.weight !== undefined) o.weight = l.weight;
    if (l.opacity !== undefined) o.opacity = l.opacity;
    if (Object.keys(o).length) vpOverrides[id] = o;
  }
  return { vpHidden, vpOverrides };
}

/** Rows that pass the list filter (`frame`: the active viewframe's settings, for Viewport overrides). */
export function listFiltered(rows: LayerRow[], list: ListFilter, frame: FrameState | null): LayerRow[] {
  switch (list) {
    case 'hidden':
      return rows.filter((r) => !r.show);
    case 'locked':
      return rows.filter((r) => r.lock);
    case 'noplot':
      return rows.filter((r) => !r.plot);
    case 'overrides':
      return rows.filter((r) => !!frame && (frame.vpHidden.has(r.id) || !!frame.vpOverrides[r.id]));
    default:
      return rows;
  }
}

/** Says what went wrong (an `error: …` answer) in the console; true when it went through. */
function ok(result: string): boolean {
  if (!result.startsWith('error')) return true;
  engine.log('warn', 'layers', result.replace(/^error:\s*/, ''));
  return false;
}

/** Runs several edits as one undo step (in each history they touch), then lets every panel read the cave again. */
export function edit(run: () => string[] | string | void): boolean {
  let good = true;
  try {
    engine.editGroup(() => {
      const r = run();
      for (const x of Array.isArray(r) ? r : r ? [r] : []) good = ok(x) && good;
    });
  } finally {
    changed();
  }
  return good;
}

const bit = (on: boolean) => (on ? '1' : '0');

/** Sets a switch, the name, note or a look part on several layers, one step. */
export const setLayers = (ids: string[], part: LayerPart, value: string): boolean => edit(() => ids.map((id) => engine.layerSet(id, part, value)));
/** Switches Show, Lock or Plot of several layers, one step. */
export const switchLayers = (ids: string[], part: 'show' | 'lock' | 'plot', on: boolean): boolean => setLayers(ids, part, bit(on));
/** Switches several trips, one step. */
export const switchTrips = (ids: string[], part: 'show' | 'lock' | 'plot', on: boolean): boolean => edit(() => ids.map((t) => engine.tripSwitch(t, part, on)));
/** Switches several trips on layers (`<trip>|<layer>`), one step. */
export const switchTripLayers = (keys: string[], part: 'show' | 'lock' | 'plot', on: boolean): boolean =>
  edit(() => keys.map((k) => { const [t, l] = k.split('|'); return engine.tripLayerSwitch(t, l, part, on); }));

/** Changes the active viewframe's overrides of `ids` (a part `null` clears it), one step in Layers: an edit undoes in
 *  the panel where it was made (the Sheet panel's own frame edits stay in Sheets). */
export function vpSet(ids: string[], patch: { [K in keyof FrameLayer]?: FrameLayer[K] | null }): boolean {
  const f = activeFrame();
  if (!f || !ids.length) return false;
  return edit(() => engine.sheetSetFrameIn(f.sheet, f.frame, { layers: Object.fromEntries(ids.map((id) => [id, patch])) }, 'layers'));
}

/** Hides (or shows again) trips or trips on layers in the active viewframe only, one step in Layers. */
export function vpTrips(keys: string[], hide: boolean): boolean {
  const f = activeFrame();
  if (!f || !keys.length) return false;
  return edit(() => engine.sheetSetFrameIn(f.sheet, f.frame, { trips: Object.fromEntries(keys.map((k) => [k, hide ? false : null])) }, 'layers'));
}

/** Hide in all viewframes except current: VP Show off for `ids` in every other frame of every sheet, one step in Layers. */
export function hideExceptCurrent(ids: string[]): boolean {
  const f = activeFrame();
  return !!f && ids.length > 0 && edit(() => engine.sheetHideExcept(f.sheet, f.frame, ids, 'layers'));
}

/** Remove viewport overrides of `ids` ([] every layer) in the active frame, or in every frame of every sheet, one step
 *  in Layers. */
export function removeOverrides(ids: string[], everywhere: boolean): boolean {
  const f = activeFrame();
  return !!f && edit(() => engine.sheetRemoveOverrides(f.sheet, everywhere ? '' : f.frame, ids, 'layers'));
}

/** Every picked thing in the cave: the selected lines, then the picked stations, legs, splays, photos and notes. */
export function pickedThings(): string[] {
  const survey = cave.picks.filter((p) => ['station', 'leg', 'splay', 'photo', 'voice'].includes(p.kind)).map((p) => p.id);
  return [...new Set([...selectedIds(), ...survey])];
}

/** The panel the picked lines were picked in (their history takes a move), the Map when it cannot tell. */
export function pickScope(): Scope {
  const first = selectedIds()[0];
  return (first && engine.lineInfo(first)?.view) || 'map';
}

/** The layers the picked things are on, each once. */
export function pickedLayers(): string[] {
  const ids = pickedThings();
  if (!ids.length) return [];
  try {
    return [...new Set(engine.layersOf(ids).filter((l): l is string => !!l))];
  } catch {
    return [];
  }
}

/** The layers picked in the Layers panel (the app's pick, kind `layer`). */
export function pickedLayerIds(): string[] {
  return cave.picks.filter((p) => p.kind === 'layer').map((p) => p.id);
}

/** The cave open now (a held selection belongs to it only). */
const caveNow = (): string => {
  try {
    return String(engine.docSerial());
  } catch {
    return '';
  }
};

/** Picks these layer rows (none: lets go of the picked layers). Drawn things selected are held for a move
 *  (`heldForMove`: picking a layer lets go of them, as any pick of its own kind does). */
export function pickLayers(ids: string[]) {
  const sel = selectedIds();
  const keep = sel.length ? { ids: sel, scope: pickScope() as string, cave: caveNow() } : pickedLayerIds().length ? { ...heldForMove, ids: [...heldForMove.ids] } : null;
  if (ids.length) setPicks(ids.map((id) => ({ kind: 'layer' as const, id })));
  else clearPick();
  if (ids.length && keep) Object.assign(heldForMove, keep);
}

/** The drawn things held for a move that are still in the open cave (deleted or undone ones, and another cave's, drop out). */
export function heldObjects(): string[] {
  void heldForMove.ids.length;
  if (!heldForMove.ids.length || !pickedLayerIds().length || heldForMove.cave !== caveNow()) return [];
  try {
    const on = engine.layersOf(heldForMove.ids);
    return heldForMove.ids.filter((_, i) => !!on[i]);
  } catch {
    return [];
  }
}

/** The drawn things a move acts on: those selected now, else those held when layer rows were picked. */
export function objectsToMove(): { ids: string[]; scope: Scope } {
  const sel = selectedIds();
  if (sel.length) return { ids: sel, scope: pickScope() };
  return { ids: heldObjects(), scope: heldForMove.scope as Scope };
}

/** Moves the picked drawn things (or those held while layer rows are picked) onto `layer`, one step in the panel they
 *  were picked in; held ones are selected again after. */
export function movePickedTo(layer: string): boolean {
  const { ids, scope } = objectsToMove();
  if (!ids.length) return false;
  const wasHeld = !selectedIds().length;
  const r = engine.layerMove(ids, layer, scope);
  if (wasHeld) {
    clearPick();
    selectIds(ids);
  }
  changed();
  return ok(r);
}

/** New layer from picked: a layer of your own named `name` holding the picked drawn things. Its id, or ''. */
export function newFromPicked(name: string): string {
  const r = engine.layerNewFrom(selectedIds(), name);
  changed();
  if (!ok(r)) return '';
  pickLayers([r]);
  return r;
}

/** A name not yet taken by a listed layer: `base`, or `base 2`, `base 3`, ... */
export function freeName(base: string, taken: string[]): string {
  const t = new Set(taken.map((n) => n.trim().toLowerCase()));
  if (!t.has(base.toLowerCase())) return base;
  let n = 2;
  while (t.has(`${base} ${n}`.toLowerCase())) n++;
  return `${base} ${n}`;
}

/** Select objects on layer: picks the drawn things on the layers (the survey stays as it is). How many were picked. */
export function selectOnLayers(layers: string[]): number {
  const ids = layers.flatMap((l) => engine.layerThings(l)).filter((id) => !!engine.lineInfo(id));
  clearPick();
  selectIds(ids);
  return ids.length;
}

/** Isolate: only `ids` shown, the rest hidden as they were kept, one step. */
export const isolate = (ids: string[]): boolean => ids.length > 0 && edit(() => engine.layerIsolate(ids));
/** Unisolate: every layer back as it was. */
export const unisolate = (): boolean => edit(() => engine.layerUnisolate());

/** Show all (or Hide all) layers, one step. */
export function showAll(on: boolean, data: LayersData = readLayers()): boolean {
  return switchLayers(data.rows.filter((r) => r.show !== on).map((r) => r.id), 'show', on);
}

/** Unlock every layer and trip, one step. */
export function unlockAll(data: LayersData = readLayers()): boolean {
  return edit(() => [
    ...data.rows.filter((r) => r.lock).map((r) => engine.layerSet(r.id, 'lock', '0')),
    ...data.trips.filter((t) => t.lock).map((t) => engine.tripSwitch(t.id, 'lock', false)),
  ]);
}

/** The default layer of a kind (`wall`, `station`, `sym-…`'s family) among the listed rows, if something is on it. */
export function defaultLayerOf(kind: string, rows: LayerRow[]): string | undefined {
  return rows.find((r) => r.kind === kind)?.id;
}

/** Saves the layers as state `name` (or updates state `id` in place of the one there, keeping its name), one step. */
export function saveState(name: string, replace = ''): boolean {
  return edit(() => {
    const out: string[] = [];
    if (replace) out.push(engine.layerStateDelete(replace));
    const r = engine.layerStateSave(name);
    if (!r.startsWith('error')) layersUi.state = r;
    out.push(r);
    return out;
  });
}

/** Saves saved state `id` as `<name>.cavelayers` (the share sheet on iOS, a download elsewhere). */
export async function exportState(id: string, name: string): Promise<void> {
  const text = engine.layerStateExport(id);
  if (!ok(text)) return;
  const safe = name.replace(/[\\/:*?"<>|]+/g, ' ').trim() || 'Layer state';
  await deliverExport(`${safe}.cavelayers`, text, 'application/json');
}

/** Asks for a `.cavelayers` file and adds it as a new saved state (chosen in the States list); one step in `layers`. */
export function importState(): void {
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = '.cavelayers,.json,application/json';
  input.onchange = async () => {
    const f = input.files?.[0];
    if (!f) return;
    const text = await f.text();
    edit(() => {
      const r = engine.layerStateImport(text);
      if (!r.startsWith('error')) layersUi.state = r;
      return r;
    });
  };
  openPicker(input);
}

let scanMemo: { data: LayersData; hidden: Set<string> | null } | null = null;

/** Whether the scans of trip `trip` show: the Scans layer, the trip and the trip on the Scans layer all shown, and the
 *  trip not held back for now (the survey timeline). */
export function scanTripShown(trip: string): boolean {
  if (filter.hiddenTrips.includes(trip)) return false;
  const data = layersData();
  if (scanMemo?.data !== data) {
    const scan = data.rows.find((r) => r.kind === 'scan');
    const hidden = scan && !scan.show ? null : new Set(data.trips.filter((t) => !t.show || (!!scan && t.layers.some((l) => l.layer === scan.id && !l.show))).map((t) => t.id));
    scanMemo = { data, hidden };
  }
  return !!scanMemo.hidden && !scanMemo.hidden.has(trip);
}
