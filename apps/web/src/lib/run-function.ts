// Runs one of the catalogue's functions (lib/function-catalog.ts) the way its ribbon button would, with the options a
// shortcut presets set first. This is what a typed alias or a key combination ends in. Each function answers '' when
// it ran, else why it could not, in words (shown beside the cursor).
import { setViewHold, viewHold } from './view-hold';
import { armTool, cave, changed, clearPick, drawPreset, haloOn, option, selectIds, selectedIds, setOption, setUnits } from './cave.svelte';
import { aliases } from './aliases.svelte';
import type { OptionValue, Shortcut } from './aliases.ts';
import { engine, setDrawLayerSource, type Scope } from './engine';
import { caveFolder, openCave, saveCave } from './files';
import { applyFreeze, thawAll } from './freeze-apply';
import { applyJoin } from './join-apply';
import { LOOK_FROM, mapCommands } from './map-commands';
import { lastView, selectAllInLastView } from './select-all';
import { shelf } from './shelf.svelte';
import { snap, toggleSnap } from './snap.svelte';
import { surface } from './surface.svelte';
import { deleteSelection, endCopy, pasteFromMenu, startCopy } from './view-clip.svelte';
import { PANELS, activePanelId, resetLayout, togglePanel } from './workspace.svelte';
import { account } from './account.svelte';
import { capabilitiesFor, panelAllowed } from './capabilities';
import { pending, stopWaiting, wait } from './pending.svelte';
import { cancelPlacement } from './placing';
import { planJoin } from './join-apply';
import { frozenBySelection } from './freeze-apply';
import { clipsAt, openClipWalls } from './clip-walls.svelte';
import { sayAtCursor } from './cursor-note.svelte';

/** The station picked now (the first one), or ''. */
const pickedStation = (): string => (cave.pick.kind === 'station' ? cave.pick.id : (cave.picks.find((p) => p.kind === 'station')?.id ?? ''));

type Options = Record<string, OptionValue>;

/** Sets the running command's options a shortcut names (`type`, `fill`, `symbol` and `rock` choose the tool itself and
 *  are not options of it; `layer` is where it draws, held for that tool alone: `drawPreset`). */
function preset(options: Options, skip: string[]) {
  for (const [id, value] of Object.entries(options)) if (!skip.includes(id) && id !== 'layer') setOption(id, value);
}

/** The drawing functions a shortcut may give a Layer (function-catalog.ts). */
const DRAWS_ON_LAYER = new Set(['draw.line', 'draw.text', 'draw.callout', 'draw.fill', 'draw.symbol']);
// what the armed tool draws goes on the shortcut's Layer while that tool is the one it armed
setDrawLayerSource(() => (drawPreset.layer && cave.tool === drawPreset.tool ? drawPreset.layer : ''), sayAtCursor);

/** Arms a tool and remembers it as the one of its family used last (what the bare function starts next time). */
function arm(family: string, key: string) {
  cave.options[`last.${family}`] = key;
  armTool(key);
}
const last = (family: string, fallback: string) => String(cave.options[`last.${family}`] ?? fallback);

/** The history each panel keeps (CLAUDE.md: every panel that can be edited has its own Undo and Redo). */
const PANEL_SCOPE: Record<string, Scope> = { map: 'map', profile: 'profile', section: 'section', sheet: 'sheets', stations: 'stations', notebook: 'notebook', scans: 'scans', place: 'place' };

/**
 * The history Undo and Redo act on: that of the panel in use. Null when that panel keeps none (the Console, the
 * Symbols palette): then nothing is undone, never another panel's work.
 */
function scope(): Scope | null {
  const panel = activePanelId();
  if (panel) return PANEL_SCOPE[panel] ?? null;
  return ['map', 'profile', 'section'].includes(lastView()) ? (lastView() as Scope) : null; // no dock (a host of part of the app)
}
const NO_SCOPE = 'Click in the panel you want to undo in first.';

/** Whether this person may have a panel (member panels are for members only, and are not named to anyone else). */
export const mayOpenPanel = (id: string): boolean => id in PANELS && panelAllowed(id, capabilitiesFor(account.phase, account.member?.role));

/** A switch a shortcut can set on or off, or flip when it names neither. */
const flip = (now: boolean, options: Options) => (typeof options.on === 'boolean' ? options.on : !now);

const say = (job: Promise<{ ok: boolean; message: string } | string | null>) =>
  void job.then(
    (r) => r !== null && engine.log(typeof r === 'string' || r.ok ? 'info' : 'error', 'file', typeof r === 'string' ? r : r.message),
    (e) => engine.log('error', 'file', String(e)),
  );

const RUN: Record<string, (o: Options) => string | void> = {
  'draw.line': (o) => (preset(o, ['type']), arm('line', typeof o.type === 'string' ? o.type : last('line', 'wall'))),
  'draw.text': (o) => (preset(o, []), armTool('text')),
  'draw.callout': (o) => (preset(o, []), armTool('callout')),
  'draw.fill': (o) => {
    preset(o, ['fill']);
    const fill = typeof o.fill === 'string' ? o.fill : last('fill', 'fill-sand');
    if (fill.startsWith('pat:')) cave.options.customFill = fill.slice(4);
    cave.options['last.fill'] = fill;
    armTool(fill.startsWith('pat:') ? 'fill-custom' : fill);
  },
  'draw.symbol': (o) => {
    preset(o, ['symbol']);
    const symbol = typeof o.symbol === 'string' ? o.symbol : last('symbol', '');
    if (!symbol) return 'No symbol has been used yet: pick one in the Symbols panel, or give the alias a symbol.';
    arm('symbol', symbol);
  },
  'draw.brush': (o) => (preset(o, ['rock']), arm('brush', `brush-${typeof o.rock === 'string' ? o.rock : last('brush', 'brush-blocks').slice(6)}`)),
  'edit.eraser': (o) => (preset(o, []), armTool('eraser')),
  'edit.trim': (o) => (preset(o, []), armTool('trim')),
  'edit.join': () => applyJoin(),
  'edit.freeze': () => (applyFreeze().length ? '' : 'Nothing selected can be frozen.'),
  'edit.copy': () => (selectedIds().length ? startCopy() : 'Nothing is selected.'),
  'edit.paste': () => void pasteFromMenu(),
  'edit.delete': () => (selectedIds().length ? (deleteSelection(), changed()) : 'Nothing is selected.'),
  'edit.select-all': () => (selectAllInLastView() ? '' : 'Click in a view first.'),
  'edit.undo': () => {
    const s = scope();
    return !s ? NO_SCOPE : engine.undo(s) ? changed() : 'Nothing to undo here.';
  },
  'edit.redo': () => {
    const s = scope();
    return !s ? NO_SCOPE : engine.redo(s) ? changed() : 'Nothing to redo here.';
  },
  'edit.done': () => (endCopy(), armTool('')),
  'edit.cancel': () => (endCopy(), armTool(''), selectIds([]), clearPick()),
  'view.zoom-extents': () => (mapCommands.fit ? mapCommands.fit() : 'The Map is not open.'),
  'view.look': (o) => (mapCommands.look ? mapCommands.look(LOOK_FROM[String(o.direction ?? 'top')] ?? LOOK_FROM.top) : 'The Map is not open.'),
  'view.units': (o) => setUnits(o.units === 'metric' || o.units === 'imperial' ? o.units : cave.units === 'metric' ? 'imperial' : 'metric'),
  'snap.toggle': (o) => {
    if (flip(snap.on, o) !== snap.on) toggleSnap();
  },
  'view.ink': (o) => setOption('handInk', flip(option('handInk', false), o)),
  'view.layer-looks': (o) => setOption('layerLooks', flip(option('layerLooks', false), o)),
  'view.depth-shade': (o) => setOption('depthShade', flip(option('depthShade', false), o)),
  'view.halo': (o) => {
    // the halo is kept in the cave (spec 2026-12-14-sheets-frames-registry decision 25): one undo step in Settings
    const r = engine.setHalo('show', flip(haloOn(), o) ? 1 : 0);
    changed();
    return r === 'ok' ? undefined : r;
  },
  'view.lock': (o) => setViewHold(flip(viewHold() === 'lock', o) ? 'lock' : 'free'),
  'view.pin': (o) => setViewHold(flip(viewHold() === 'pin', o) ? 'pin' : 'free'),
  'view.thaw-all': () => thawAll(),
  'view.reset-layout': () => resetLayout(),
  'file.caves': () => void (shelf.open = true),
  'file.new': () => void (cave.newDialog = true),
  'file.open': () => say(openCave()),
  'file.save-copy': () => say(saveCave(true)),
  'file.folder': () => say(caveFolder()),
  'file.surface': () => void (surface.dialog = true),
  'app.aliases': () => void (aliases.open = true),
  'draw.clip-walls': (o) => (preset(o, []), openClipWalls(pickedStation())),
};

/**
 * The functions that act on a selection. Each can be started first and given its objects after: `ready` says whether
 * what is selected now is enough to carry it out, `name` and `ask` are what the cursor says while it waits for more.
 */
const NEEDS: Record<string, { name: string; ask: string; ready: () => boolean }> = {
  'edit.freeze': { name: 'Freeze', ask: 'select what to hide', ready: () => frozenBySelection().length > 0 },
  'edit.join': { name: 'Join', ask: 'select the lines that meet end to end', ready: () => planJoin(selectedIds()).length > 0 },
  'edit.copy': { name: 'Copy', ask: 'select what to copy', ready: () => selectedIds().length > 0 },
  'edit.delete': { name: 'Delete', ask: 'select what to delete', ready: () => selectedIds().length > 0 },
  'draw.clip-walls': { name: 'Walls from clips', ask: 'pick a station with clips', ready: () => clipsAt(pickedStation()).length > 0 },
};

/** How many things are selected now (lines and survey picks), for the waiting command's count. */
export const selectedCount = (): number => selectedIds().length + cave.picks.length;

/** True when the waiting command has what it needs: Enter or Space will carry it out. */
export const pendingReady = (): boolean => !!pending.shortcut && !!NEEDS[pending.shortcut.fn]?.ready();

/**
 * Enter or Space while a command waits for its objects: carries it out on what is selected. With too little selected
 * it goes on waiting and says what it still needs. Answers '' when it ran.
 */
export function confirmPending(): string {
  const s = pending.shortcut;
  if (!s) return '';
  const need = NEEDS[s.fn];
  if (need && !need.ready()) return `${need.name}: ${need.ask} first.`;
  stopWaiting();
  return runShortcut(s);
}

/** Escape while a command waits: it is dropped, and what was gathered for it is let go. */
export function cancelPending() {
  if (!pending.shortcut) return;
  stopWaiting();
  selectIds([]);
  clearPick();
}

/** The shortcut run last, for Repeat (Space or Enter with nothing typed). */
let lastRun: Shortcut | null = null;

/** True when this version can run the function. */
export const canRun = (fn: string): boolean => fn === 'edit.repeat' || fn in RUN || (fn.startsWith('panel.') && mayOpenPanel(fn.slice(6)));

/** Runs a shortcut: its options are set, then its function starts. Answers '' when it ran, else why not. */
export function runShortcut(s: Shortcut): string {
  if (s.fn === 'edit.repeat') return lastRun ? runShortcut(lastRun) : 'Nothing has been run yet.';
  cancelPlacement(); // a vertex still following the pointer from a grip's menu is dropped: the new command takes over
  // a function that acts on a selection, started with nothing it can act on: it waits for its objects
  const need = NEEDS[s.fn];
  if (need && !need.ready()) {
    armTool(''); // clicks select while it waits
    wait(s, need.name, need.ask);
    lastRun = s;
    return '';
  }
  stopWaiting(); // anything else started takes a waiting command's place
  let said: string | void;
  if (s.fn.startsWith('panel.') && mayOpenPanel(s.fn.slice(6))) said = togglePanel(s.fn.slice(6));
  else if (s.fn in RUN) said = RUN[s.fn](s.options);
  else return 'This version of CaveCAD does not have that function.';
  const layer = typeof s.options.layer === 'string' ? s.options.layer.trim() : '';
  if (!said && layer && cave.tool && DRAWS_ON_LAYER.has(s.fn)) {
    drawPreset.tool = cave.tool;
    drawPreset.layer = layer;
  }
  if (!said) lastRun = s;
  return said || '';
}

/** Runs the last shortcut again; '' when it ran. */
export const repeatLast = (): string => runShortcut({ id: '', fn: 'edit.repeat', alias: '', keys: '', options: {} });
