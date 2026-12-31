// Trim & Place's state and what it does, shared by the panel, its page and small view, and its ribbon tab
// (spec 2026-12-31-trim-and-place-design). Everything about a sketch is kept in the cave by the engine's own doors, each
// a small edit of its own, so two people on one page both keep what they did.
import { cave, changed } from './cave.svelte';
import { engine, type ScanSketch, type SketchKind, type SketchTry } from './engine';
import { currentIdentity } from './identity';
import type { Live } from './live-scan';
import { loadSubjects, writeById } from './property-defs';
import { room } from './room.svelte';
import { SKETCH, scanRefId } from './scan-ref';
import { scanKind } from './scan-tree';
import { scans, select } from './scans.svelte';
import { area } from './place-words';

export interface Ask {
  x: number;
  y: number;
  text: string;
  /** The text is a guess: nothing was typed. */
  guess: boolean;
  /** The station whose name is being changed. */
  was?: string;
}

export const place = $state({
  list: [] as ScanSketch[],
  /** Pages marked complete. */
  done: [] as string[],
  sel: '',
  /** A spot waiting for its station's name. */
  ask: null as Ask | null,
  tab: 'plan' as SketchKind,
  hideDone: false,
  message: '',
  /** The size of the page on show (scan pixels), once its picture is here. */
  size: null as { w: number; h: number } | null,
  /** A point of it is being dragged, or it is being turned. */
  dragging: false,
});

/** Nothing here can be changed by someone who only watches. */
export const watching = (): boolean => room.role === 'watcher';

/** The pages that can be worked on: pictures (a PDF is brought in as pictures). */
export const placePages = (): string[] => scans.shown.filter((p) => scanKind(p) !== 'pdf' && !(place.hideDone && place.done.includes(p) && p !== scans.selected));
/** The page on show ('' for none): the one Scans has too. */
export const pageOn = (): string => (scanKind(scans.selected) === 'pdf' ? '' : scans.selected);
export const picked = (): ScanSketch | null => place.list.find((k) => k.id === place.sel && k.page === pageOn()) ?? null;

/** The picked sketch as it stands (`now`), with the change being made by hand tried on it. Kept as a plain value: its
 *  bend is read thousands of times a frame, which watched state would make a hundred times slower. */
export const trying = new (class {
  now = $state.raw<SketchTry | null>(null);
})();

/** The picked sketch while it is being dragged or turned, for the open Map, Profile and Cross Section (lib/live-scan.ts); null when nothing is. */
export const liveSketch = (): Live | null => {
  const k = picked();
  return k && place.dragging && trying.now ? { sketch: k, spot: trying.now.standing.spot } : null;
};

/** Nothing is picked, asked about or being moved any more. */
export function letGo(): void {
  place.sel = '';
  place.ask = null;
  trying.now = null;
  place.dragging = false;
}

/** Reads the sketches again after any change to the cave. */
export function refreshPlace(): void {
  place.list = engine.sketchList(cave.adjusted);
  place.done = engine.scanCompleted();
  if (place.sel && !place.list.some((k) => k.id === place.sel)) {
    place.sel = '';
    place.ask = null;
  }
}

/** Runs an edit; what went wrong is said in the panel. */
export function act(run: () => string): boolean {
  const r = run();
  const bad = r.startsWith('error: ');
  place.message = bad ? r.slice(7) : '';
  if (!bad) changed();
  return !bad;
}

export function turnTo(path: string): void {
  if (path === scans.selected) return;
  select(path);
  letGo();
  place.message = '';
}

export function step(by: number): void {
  const all = placePages();
  const next = all[all.indexOf(pageOn()) + by];
  if (next) turnTo(next);
}

export function pickSketch(id: string): void {
  const k = place.list.find((q) => q.id === id);
  if (!k) return;
  turnTo(k.page);
  place.sel = id;
  place.ask = null;
  if (k.kind) place.tab = k.kind;
}

/** Keeps a loop drawn on the page. After a cross section the next one starts as one too. */
export function addSketch(outline: [number, number][], tolerance: number): void {
  const before = place.list.filter((k) => k.page === pageOn());
  const kind = before.length && before[before.length - 1].kind === 'section' ? 'section' : '';
  if (outline.length < 3 || area(outline) < 400) return;
  act(() => {
    const r = engine.sketchAdd(pageOn(), outline, tolerance, kind, currentIdentity().userId);
    if (r.startsWith('ok:')) place.sel = r.slice(3);
    return r;
  });
  place.ask = null;
  if (kind) place.tab = kind;
}

export function wholePage(): void {
  const s = place.size;
  if (s) addSketch([[0, 0], [s.w, 0], [s.w, s.h], [0, s.h]], 0);
}

/** The picked sketch as a thing the property registry knows. */
export const subject = (id: string) => loadSubjects({ scans: [scanRefId({ trip: SKETCH, view: 'page', path: id })] });
/** Writes one of its settings the way every other place that has the setting does. */
export const setProp = (prop: string, value: string | number | boolean): boolean => act(() => writeById(prop, subject(place.sel), value).result);

export function setKind(kind: SketchKind): void {
  if (picked()?.kind === kind) return;
  place.ask = null;
  if (setProp('sketch.kind', kind)) place.tab = kind;
}

export function removeSketch(): void {
  const id = place.sel;
  if (id && act(() => engine.sketchRemove(id))) place.sel = '';
}

/** Keeps the sketch: it greys out on the page and its card closes. */
export function complete(): void {
  if (picked()?.ready && setProp('sketch.done', true)) {
    place.sel = '';
    place.ask = null;
  }
}

/** Gives the spot being asked about its station. */
export function take(name: string): void {
  const [k, ask] = [picked(), place.ask];
  if (!k || !ask || !name.trim()) return;
  const ok = act(() =>
    engine.editGroup(() => {
      const r = engine.sketchSetPin(k.id, name, ask.x, ask.y);
      const moved = ask.was && k.kind !== 'section' && ask.was.trim().toUpperCase() !== name.trim().toUpperCase();
      return r === 'ok' && moved ? engine.sketchRemovePin(k.id, ask.was!) : r;
    }),
  );
  if (ok) place.ask = null;
}

export function togglePageDone(): void {
  const page = pageOn();
  const was = place.done.includes(page);
  if (page && act(() => writeById('scanpage.complete', loadSubjects({ scanPages: [page] }), !was).result) && !was) step(1);
}
