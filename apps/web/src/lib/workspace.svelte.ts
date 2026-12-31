// The dockable workspace: panels you can drag, resize, tab together, float, maximize, minimize,
// hide and bring back. Layout is remembered in the browser; a layout that no longer fits the
// current panels is discarded rather than trusted.
// The all-in-one bundle is used on purpose: it is the only build that carries dockview's styles.
import { createDockview, themeDark, themeLight } from 'dockview-core/dist/dockview-core.js';
import { snapEdge, transpose, type Grid } from './dock-tidy';
import { isRealSwitch } from './panel-tabs';
import type { DockviewApi } from 'dockview-core';
import { untrack, type Component } from 'svelte';
import { GroupActions, SveltePanel } from './dock-parts';
import { setOption } from './cave.svelte';
import { setLayoutHost } from './layouts.svelte';
import { isDark, onTheme } from './theme';
import MapPanel from '../panels/MapPanel.svelte';
import ConsolePanel from '../components/Console.svelte';
import ProfilePanel from '../panels/ProfilePanel.svelte';
import SectionPanel from '../panels/SectionPanel.svelte';
import SymbolsPanel from '../panels/SymbolsPanel.svelte';
import SheetPanel from '../panels/SheetPanel.svelte';
import { sheetTab } from '../components/tabs/sheet-tab';
import { notebookTab } from '../components/tabs/notebook-tab';
import { profileTab, sectionTab } from '../components/tabs/view-tabs';
import { mapTab } from '../components/tabs/map-tab';
import { scansTab } from '../components/tabs/scans-tab';
import { layersTab } from '../components/tabs/layers-tab';
import NotebookPanel from '../panels/NotebookPanel.svelte';
import ScansPanel from '../panels/ScansPanel.svelte';
import PhotosPanel from '../panels/PhotosPanel.svelte';
import VideosPanel from '../panels/VideosPanel.svelte';
import NotesPanel from '../panels/NotesPanel.svelte';
import { showInCave } from './pad-cave.svelte';
import CaversPanel from '../panels/CaversPanel.svelte';
import SurveyPanel from '../panels/SurveyPanel.svelte';
import PatternsPanel from '../panels/PatternsPanel.svelte';
import RoomsPanel from '../panels/RoomsPanel.svelte';
import ChatPanel from '../panels/ChatPanel.svelte';
import HandbookPanel from '../panels/HandbookPanel.svelte';
import LayersPanel from '../panels/LayersPanel.svelte';
import { showInstruments } from './features';
import { capabilitiesFor, panelAllowed } from './capabilities';
import { account, whenPhaseKnown } from './account.svelte';
import { CAPTURE } from './capture-build';
import { layoutKeeps, nonMemberPhase, requestFate } from './account-api';
import { phone, showPhoneTab } from './phone.svelte';
import { onPad } from './on-pad';
import type { Group } from '../components/Ribbon.svelte';
import { knownPanels } from './known-panels';

const LAYOUT_KEY = 'cavecad.layout.v1';

interface PanelDef {
  title: string;
  component: Component;
  /** Height in pixels when first opened below another panel. */
  height?: number;
  /** Width in pixels when first opened beside another panel. */
  width?: number;
  /** When closed and opened, join the group holding this panel as a tab, if it is open. */
  openWithin?: string;
  /** The panel's own contextual ribbon tab, shown while it is the active panel (spec 2026-12-23-panel-tabs-design). */
  tab?: () => Group[];
}

/** Every panel the workspace can show. Add new panels here. */
export const PANELS: Record<string, PanelDef> = {
  map: { title: 'Map', component: MapPanel, tab: mapTab },
  profile: { title: 'Profile', component: ProfilePanel, width: 460, tab: profileTab },
  // opened by a person, it joins the Profile's cell as a tab, so the Map is never split
  // in two (the tutorial's grid leaves the Cross Section out, and its select step must keep the Map whole and zoomed)
  section: { title: 'Cross Section', component: SectionPanel, width: 460, tab: sectionTab, openWithin: 'profile' },
  symbols: { title: 'Symbols', component: SymbolsPanel, width: 300 },
  notebook: { title: 'Notebook', component: NotebookPanel, height: 320, tab: notebookTab },
  // instrument work is not ready yet: a saved layout that holds the Survey panel is dropped for the default
  ...(showInstruments ? { survey: { title: 'Device Capture', component: SurveyPanel, width: 380 } } : {}),
  scans: { title: 'Scans', component: ScansPanel, width: 720, tab: scansTab, openWithin: 'notebook' }, // never over the Map: it shows the sketch being dragged
  photos: { title: 'Photos', component: PhotosPanel, width: 420, openWithin: 'scans' },
  videos: { title: 'Videos', component: VideosPanel, width: 420, openWithin: 'photos' },
  notes: { title: 'Notes', component: NotesPanel, width: 380, openWithin: 'scans' },
  cavers: { title: 'Cavers', component: CaversPanel, width: 380, openWithin: 'notebook' },
  sheet: { title: 'Sheet', component: SheetPanel, width: 520, tab: sheetTab },
  patterns: { title: 'Patterns', component: PatternsPanel, width: 560 },
  console: { title: 'Console', component: ConsolePanel, height: 260 },
  rooms: { title: 'Rooms', component: RoomsPanel, width: 460, height: 360 },
  chat: { title: 'Chat', component: ChatPanel, width: 360, height: 360, openWithin: 'rooms' },
  handbook: { title: 'Handbook', component: HandbookPanel, width: 520, openWithin: 'profile' },
  layers: { title: 'Layers', component: LayersPanel, width: 520, openWithin: 'notebook', tab: layersTab },
};

/** Which panels are open right now (drives the View tab's toggles). */
/** Which panels are open, and which of those can be seen right now (not behind another tab). */
/** `active` is the active panel (the one last clicked into), '' when none. `shown` counts `showPanel` calls, so the
 *  ribbon brings a panel's tab to the front even when that panel was already the active one. `switched` counts the
 *  times the person switched panels themselves (not a layout loading, a panel closing or one opened from the View tab). */
export const panelState = $state<{ open: Record<string, boolean>; visible: Record<string, boolean>; active: string; shown: number; switched: number }>({ open: {}, visible: {}, active: '', shown: 0, switched: 0 });

let api: DockviewApi | null = null;
/** The person's own arrangement while the tutorial's grid is on screen (null when it is not): put back when the tutorial ends. */
let beforeTutorial: ReturnType<DockviewApi['toJSON']> | null = null;
/** When a pointer last went down in the dock (a panel or its dockview tab), so an active change it causes is a switch. */
let pointerAt = -Infinity;

function refreshOpen() {
  for (const id of Object.keys(PANELS)) {
    const panel = api?.getPanel(id);
    panelState.open[id] = panel !== undefined;
    panelState.visible[id] = !!panel?.api.isVisible;
  }
  const raw = api?.activePanel?.id ?? '';
  const id = raw in PANELS ? raw : '';
  const prev = panelState.active;
  if (isRealSwitch({ prev, next: id, prevOpen: !!api?.getPanel(prev), pointerRecent: performance.now() - pointerAt < 800 })) panelState.switched++;
  panelState.active = id;
}

/**
 * The grid every new person starts with, and the one the tutorial lays out (Nathan, 2026-12-23): the Map on the left at
 * full height and 60% of the width; on the right, the Profile above (Cross Section and Symbols as tabs behind it) and
 * the Notebook below (Scans behind it). Three panes only; a panel opened later joins a cell as a tab.
 * `extras` adds the tab behind the Profile that the tutorial leaves out (Cross Section).
 */
function gridLayout(a: DockviewApi, extras: boolean) {
  a.clear();
  const add = (id: string, position?: { referencePanel: string; direction: 'right' | 'below' | 'within' }) => {
    if (keeps(id) && id in PANELS) a.addPanel({ id, component: id, title: PANELS[id].title, ...(position ? { position } : {}) });
  };
  add('map');
  add('profile', { referencePanel: 'map', direction: 'right' });
  if (extras) add('section', { referencePanel: 'profile', direction: 'within' });
  add('symbols', { referencePanel: 'profile', direction: 'within' });
  add('notebook', { referencePanel: 'profile', direction: 'below' });
  add('scans', { referencePanel: 'notebook', direction: 'within' });
  a.getPanel('profile')?.api.setActive();
  a.getPanel('notebook')?.api.setActive();
  a.getPanel('map')?.api.setActive();
  // initial sizes are only a hint to dockview; set them outright (when the workspace has a size yet)
  const w = el0Width();
  const h = el0Height();
  if (w > 0) a.getPanel('map')?.group.api.setSize({ width: Math.round(w * 0.6) });
  if (h > 0) a.getPanel('profile')?.group.api.setSize({ height: Math.round(h * 0.5) });
}

function defaultLayout(a: DockviewApi) {
  gridLayout(a, true);
}

/** Whether the person may have this panel (member panels are for members only). */
const allowed = (id: string) => panelAllowed(id, capabilitiesFor(account.phase, account.member?.role));

/** Whether a panel stays in a layout put on screen: while who the person is is not known yet (and for any member),
 *  nothing is taken out; someone known not to be a member loses the member panels. */
const keeps = (id: string) => id in PANELS && layoutKeeps(account.phase, allowed(id));

/** Takes the panels this person may not have out of the dock, leaving the rest of the arrangement as it is. */
function prune(a: DockviewApi): boolean {
  let removed = false;
  for (const p of [...a.panels]) {
    if (keeps(p.id)) continue;
    a.removePanel(p);
    removed = true;
  }
  return removed;
}

/** A saved arrangement without the panels this version does not have (null when none are left). */
const known = <T,>(layout: T): T | null => knownPanels(layout, (id) => id in PANELS);

function restore(a: DockviewApi): boolean {
  try {
    const saved = localStorage.getItem(LAYOUT_KEY);
    if (!saved) return false;
    const layout = known(JSON.parse(saved));
    if (!layout) return false;
    a.fromJSON(layout);
    // A panel this version does not have is left out, the rest stays where it was. A layout holding a member panel is kept whole: a free
    // user just does not get that panel (the copy remembered here keeps it, for when a member signs in again).
    if (!a.panels.length || !a.panels.every((p) => p.id in PANELS)) return false;
    prune(a);
    return a.panels.length > 0;
  } catch {
    return false;
  }
}

/**
 * Flips a plain grid of panels the other way round (rows to columns, or columns to rows; see dock-tidy.ts), so the
 * edge that ran right across it is split into one edge per row or column. True when it did.
 */
function flip(a: DockviewApi): boolean {
  const json = a.toJSON();
  const grid = transpose(json.grid as unknown as Grid);
  if (!grid) return false;
  try {
    a.fromJSON({ ...json, grid: grid as unknown as typeof json.grid });
    return true;
  } catch {
    try {
      a.fromJSON(json);
    } catch {
      /* the dock keeps what it has */
    }
    return false;
  }
}

/**
 * Edge snapping: while an edge between panels is dragged, a line shows when it comes near another panel edge
 * running the same way (in the column beside it, or the window's own edge); let go there and it lines up exactly.
 */
function snapEdges(el: HTMLElement, a: DockviewApi): () => void {
  const guide = document.createElement('div');
  guide.style.cssText = 'position:fixed;pointer-events:none;z-index:50;background:var(--dv-active-sash-color,#0a84ff);display:none;';
  document.body.appendChild(guide);
  let drag: { sash: HTMLElement; across: boolean } | null = null; // across: the edge runs left-right and moves up-down
  const centre = (r: DOMRect, across: boolean) => (across ? r.top + r.height / 2 : r.left + r.width / 2);
  const target = (): { at: number; to: number; rect: DOMRect } | null => {
    if (!drag) return null;
    const rect = drag.sash.getBoundingClientRect();
    const at = centre(rect, drag.across);
    const others = [...el.querySelectorAll<HTMLElement>('.dv-sash')]
      .filter((s) => s !== drag!.sash && s.closest('.dv-split-view-container')?.classList.contains('dv-horizontal') === !drag!.across)
      .map((s) => centre(s.getBoundingClientRect(), drag!.across));
    const to = snapEdge(at, others);
    return { at, to, rect };
  };
  const show = () => {
    const t = target();
    if (!t || t.to === t.at || !drag) return void (guide.style.display = 'none');
    const box = el.getBoundingClientRect();
    guide.style.display = 'block';
    if (drag.across) Object.assign(guide.style, { left: `${box.left}px`, width: `${box.width}px`, top: `${t.to - 1}px`, height: '2px' });
    else Object.assign(guide.style, { top: `${box.top}px`, height: `${box.height}px`, left: `${t.to - 1}px`, width: '2px' });
  };
  let handing = false;
  const down = (e: PointerEvent) => {
    if (handing) return;
    let sash = (e.target as HTMLElement | null)?.closest?.('.dv-sash') as HTMLElement | null;
    if (!sash || !el.contains(sash) || e.button !== 0) return;
    // An edge running right across a grid of panels (the outermost split's) would drag every row or column with it:
    // flip the grid so this spot has an edge of its own, and hand the drag to that edge.
    const outer = sash.closest('.dv-split-view-container');
    if (outer && outer.parentElement?.closest('.dv-split-view-container, .dv-grid-view')?.classList.contains('dv-grid-view') && el.contains(outer) && transpose(a.toJSON().grid as unknown as Grid)) {
      const { clientX: x, clientY: y } = e;
      e.stopPropagation();
      e.preventDefault();
      if (!flip(a)) return;
      const fresh = [...el.querySelectorAll<HTMLElement>('.dv-sash')].find((s) => {
        const r = s.getBoundingClientRect();
        return x >= r.left - 3 && x <= r.right + 3 && y >= r.top - 3 && y <= r.bottom + 3;
      });
      if (!fresh) return;
      sash = fresh;
      handing = true;
      try {
        fresh.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true, clientX: x, clientY: y, button: 0, buttons: 1, pointerId: e.pointerId, pointerType: e.pointerType, isPrimary: true }));
      } finally {
        handing = false;
      }
    }
    drag = { sash, across: !sash.closest('.dv-split-view-container')?.classList.contains('dv-horizontal') };
  };
  const move = () => drag && requestAnimationFrame(show);
  const up = () => {
    const t = target();
    const was = drag;
    drag = null;
    guide.style.display = 'none';
    if (!t || !was || t.to === t.at) return;
    const delta = t.to - t.at;
    // The panel just before the edge (above it, or left of it) grows or shrinks by the snap.
    const before = a.groups.find((g) => {
      const r = g.element.getBoundingClientRect();
      return was.across
        ? Math.abs(r.bottom - t.rect.top - t.rect.height / 2) <= 4 && r.left < t.rect.right && r.right > t.rect.left
        : Math.abs(r.right - t.rect.left - t.rect.width / 2) <= 4 && r.top < t.rect.bottom && r.bottom > t.rect.top;
    });
    if (!before) return;
    const r = before.element.getBoundingClientRect();
    before.api.setSize(was.across ? { height: r.height + delta } : { width: r.width + delta });
  };
  el.addEventListener('pointerdown', down, true);
  window.addEventListener('pointermove', move, true);
  window.addEventListener('pointerup', up, true);
  return () => {
    el.removeEventListener('pointerdown', down, true);
    window.removeEventListener('pointermove', move, true);
    window.removeEventListener('pointerup', up, true);
    guide.remove();
  };
}

/** Builds the workspace inside `el`. Returns a function that tears it down. */
export function initWorkspace(el: HTMLElement, help?: ConstructorParameters<typeof GroupActions>[0]): () => void {
  api = createDockview(el, {
    theme: isDark() ? themeDark : themeLight,
    createComponent: ({ name }) => new SveltePanel(PANELS[name].component),
    createRightHeaderActionComponent: () => new GroupActions(help),
  });
  const a = api;
  if (CAPTURE) (window as unknown as { __dock: DockviewApi }).__dock = a; // for tests, debugging and the Handbook's captures
  // the iPad's jobs show their own panels (PadJob); only the Map lives here, lifted out while it is drawn on
  const lone = onPad();
  if (lone) a.addPanel({ id: 'map', component: 'map', title: PANELS.map.title });
  else if (!restore(a)) defaultLayout(a);
  refreshOpen();
  const offSnap = snapEdges(el, a);
  // a press on a tab's close button or the group's own buttons (close, maximize) is not a switch: dockview makes the
  // next panel active before it lets go of the closed one
  // A press inside a panel's content makes it the active panel here, in the capture phase: a view that stops the press
  // (the Map's canvas does, for its own picking and orbiting) would otherwise keep dockview from seeing it.
  const down = (e: PointerEvent) => {
    const target = e.target as Element | null;
    if (target?.closest?.('.dv-default-tab-action, .dv-right-actions-container')) return;
    pointerAt = performance.now();
    if (!target?.closest?.('.dv-content-container')) return;
    const group = a.groups.find((g) => g.element.contains(target));
    const panel = group?.activePanel;
    // the group is made active, not the panel opened again: a panel's setActive puts its content back into the group
    // (taken out and appended), and a press whose target leaves the page loses its click, so the first click into an
    // inactive panel did nothing (the panel shown in a group is already that group's active panel)
    if (group && panel && a.activePanel !== panel) group.api.setActive();
  };
  el.addEventListener('pointerdown', down, true);
  // Saved layouts read the arrangement from this dock and put one back into it.
  setLayoutHost({
    capture: () => a.toJSON(),
    has: keeps, // a saved layout naming a member panel does not fit a free user's version
    apply: (layout) => {
      const before = a.toJSON();
      try {
        a.fromJSON(known(layout as Parameters<DockviewApi['fromJSON']>[0]) ?? before);
      } catch {
        try {
          a.fromJSON(before);
        } catch {
          /* the dock keeps what it has */
        }
        return false;
      }
      refreshOpen();
      return true;
    },
  });

  let timer: ReturnType<typeof setTimeout>;
  let quiet = false; // a member panel just taken out for a free user: not remembered as their own change
  const layoutSub = a.onDidLayoutChange(() => {
    refreshOpen();
    if (quiet || beforeTutorial || lone) return; // the tutorial's grid is not the person's layout: never remembered
    clearTimeout(timer);
    timer = setTimeout(() => {
      try {
        localStorage.setItem(LAYOUT_KEY, JSON.stringify(a.toJSON()));
      } catch {
        /* storage unavailable: the layout just is not remembered */
      }
    }, 300);
  });
  // Which tab is in front decides what can be seen, so a change of tab refreshes it too.
  const activeSub = a.onDidActivePanelChange(() => refreshOpen());
  const offTheme = onTheme((dark) => a.updateOptions({ theme: dark ? themeDark : themeLight }));
  // Once the person is known not to be a member (the answer came, or a sign-in ran out), member panels leave the dock.
  const offPhase = $effect.root(() => {
    $effect(() => {
      if (!nonMemberPhase(account.phase)) return;
      void account.member?.role;
      untrack(() => {
        if (!prune(a)) return;
        // the dock tells of the change in a microtask queued just now: that one is not saved
        quiet = true;
        queueMicrotask(() => (quiet = false));
        if (!a.panels.length) defaultLayout(a);
        refreshOpen();
      });
    });
  });

  return () => {
    setLayoutHost(null);
    offPhase();
    clearTimeout(timer);
    offSnap();
    el.removeEventListener('pointerdown', down, true);
    layoutSub.dispose();
    offTheme();
    activeSub.dispose();
    a.dispose();
    api = null;
  };
}

/** The key the panel arrangement on screen is kept under on this device (account-sync.ts follows it). */
export const DOCK_KEY = LAYOUT_KEY;

/** Puts an arrangement (from the account) on screen. False when it cannot be used here. */
export function applyDock(layout: unknown): boolean {
  if (!api || !layout) return false;
  const before = api.toJSON();
  try {
    const mine = known(layout as Parameters<DockviewApi['fromJSON']>[0]);
    if (!mine) return false;
    api.fromJSON(mine);
    if (!api.panels.length || !api.panels.every((p) => p.id in PANELS)) throw new Error('unknown panels');
    refreshOpen();
    return true;
  } catch {
    try {
      api.fromJSON(before);
    } catch {
      /* the dock keeps what it has */
    }
    return false;
  }
}

/** Shows a hidden panel or hides a visible one. */
export function togglePanel(id: string) {
  if (!api) return;
  const existing = api.getPanel(id);
  if (existing) {
    api.removePanel(existing);
  } else {
    const within = PANELS[id].openWithin;
    const ref = api.panels[0];
    if (within && api.getPanel(within)) {
      api.addPanel({ id, component: id, title: PANELS[id].title, position: { referencePanel: within, direction: 'within' } });
    } else api.addPanel({ id, component: id, title: PANELS[id].title, position: ref ? { referencePanel: ref.id, direction: 'below' } : undefined, initialHeight: PANELS[id].height });
  }
  refreshOpen();
}

/** Sets a panel's dockview tab title (the Map's names the open cave); nothing when the panel or the dock is not up. */
export function setPanelTitle(id: string, title: string) {
  const panel = api?.getPanel(id);
  if (panel && panel.title !== title) panel.api.setTitle(title);
}

/** The panel in use now (the one last pressed in or brought to the front), or '' before the dock is up. */
export function activePanelId(): string {
  return api?.activePanel?.id ?? '';
}

/** Brings a panel to the front, opening it first if it is closed. */
export function showPanel(id: string) {
  const fate = requestFate(account.phase, allowed(id));
  if (fate === 'later') return whenPhaseKnown(() => showPanel(id)); // asked before the account answered: waits for it
  if (fate === 'never') return; // member-only panels never open for a free user
  if (phone.on && showPhoneTab(id)) return; // the phone shows one panel at a time
  if (showInCave(id)) return; // the iPad in the cave: the Map stays
  if (onPad()) return; // and out of it a job is chosen on the shelf
  if (!api) return;
  const existing = api.getPanel(id);
  if (existing) existing.api.setActive();
  else togglePanel(id);
  api.getPanel(id)?.api.setActive();
  panelState.shown++;
}

/**
 * A layout for a Handbook clip: `panels[0]` fills the dock, each next panel is placed beside the one before it
 * (`side`, default right) at `size` CSS pixels wide (or high, for above and below). Nothing else stays open.
 */
export type Arrange = { panels: string[]; side?: ('left' | 'right' | 'above' | 'below')[]; size?: number[] };

/** Lays the dock out for a Handbook clip (handbook-clip.ts). Development and capture builds only. */
export function arrangePanels(spec: Arrange) {
  if (!CAPTURE || !api) return;
  const a = api;
  a.clear();
  spec.panels.forEach((id, i) => {
    const side = spec.side?.[i - 1] ?? 'right';
    const size = spec.size?.[i - 1];
    const across = side === 'left' || side === 'right';
    a.addPanel({
      id,
      component: id,
      title: PANELS[id].title,
      position: i ? { referencePanel: spec.panels[i - 1], direction: side } : undefined,
      ...(size ? (across ? { initialWidth: size } : { initialHeight: size }) : {}),
    });
  });
  // initial sizes are only a hint to dockview; set them outright
  spec.panels.forEach((id, i) => {
    const size = spec.size?.[i - 1];
    if (!i || !size) return;
    const side = spec.side?.[i - 1] ?? 'right';
    const g = a.getPanel(id)?.group;
    if (side === 'left' || side === 'right') g?.api.setSize({ width: size });
    else g?.api.setSize({ height: size });
  });
  refreshOpen();
}

/** Puts every panel back where it started. */
export function resetLayout() {
  if (!api) return;
  try {
    localStorage.removeItem(LAYOUT_KEY);
  } catch {
    /* ignore */
  }
  defaultLayout(api);
  refreshOpen();
}

/**
 * The arrangement for building a cave from its scans: the scans on the left, the notebook beside them
 * to type into, the map small underneath (with the profile and cross section behind it). Panels not
 * in it come back from the View tab.
 */
export function workLayout() {
  if (!api) return;
  const a = api;
  a.clear();
  a.addPanel({ id: 'scans', component: 'scans', title: PANELS.scans.title });
  a.addPanel({ id: 'notebook', component: 'notebook', title: PANELS.notebook.title, position: { referencePanel: 'scans', direction: 'right' } });
  a.addPanel({ id: 'map', component: 'map', title: PANELS.map.title, position: { referencePanel: 'notebook', direction: 'below' }, initialHeight: 200 });
  a.addPanel({ id: 'profile', component: 'profile', title: PANELS.profile.title, position: { referencePanel: 'map', direction: 'within' } });
  a.addPanel({ id: 'section', component: 'section', title: PANELS.section.title, position: { referencePanel: 'map', direction: 'within' } });
  a.panels.find((p) => p.id === 'map')?.api.setActive();
  // Narrower scans, wider notebook: its columns need the room.
  a.getPanel('scans')?.api.setSize({ width: Math.round(el0Width() * 0.38) });
  refreshOpen();
}

/**
 * The tutorial's arrangement: the Map on the left, full height, about 60% of the width (room for the drawing steps);
 * on the right the Profile (Symbols stacked behind it) above the Notebook (Scans stacked behind it). Any other panel a
 * step opens joins a cell as a tab. The person's own arrangement is kept and put back by `endTutorialLayout`.
 */
export function tutorialLayout() {
  if (!api) return;
  const a = api;
  if (!beforeTutorial) beforeTutorial = a.toJSON();
  gridLayout(a, false);
  refreshOpen();
}

/** Puts back the arrangement the tutorial's grid replaced (the default one if it cannot be read back). */
export function endTutorialLayout() {
  const saved = beforeTutorial;
  beforeTutorial = null;
  if (!api || !saved) return;
  try {
    api.fromJSON(saved);
    if (!api.panels.length) throw new Error('empty');
  } catch {
    defaultLayout(api);
  }
  refreshOpen();
}

/**
 * The In-Cave Survey arrangement, made for an iPad (mini, Air or the plain iPad) held landscape. Front and centre,
 * side by side: the live Map on the left and the Device Capture panel (the instrument, its controls and sweeps) on
 * the right, full height so its buttons never scroll away. Under the map, smaller: the Cross Section (where a
 * sweep's ring shows), with the Profile and Notebook behind it as tabs. The map is locked so it cannot
 * turn under a gloved finger.
 */
export function surveyLayout() {
  if (!api || !showInstruments) return;
  const a = api;
  const w = el0Width();
  const h = el0Height();
  a.clear();
  a.addPanel({ id: 'map', component: 'map', title: PANELS.map.title });
  a.addPanel({ id: 'survey', component: 'survey', title: PANELS.survey.title, position: { referencePanel: 'map', direction: 'right' } });
  a.addPanel({ id: 'section', component: 'section', title: PANELS.section.title, position: { referencePanel: 'map', direction: 'below' } });
  for (const id of ['profile', 'notebook']) a.addPanel({ id, component: id, title: PANELS[id].title, position: { referencePanel: 'section', direction: 'within' } });
  a.getPanel('section')?.api.setActive();
  a.getPanel('map')?.api.setActive();
  a.getPanel('survey')?.api.setActive();
  // the capture panel needs about 360 px for its buttons; the map takes the rest
  a.getPanel('survey')?.api.setSize({ width: Math.max(360, Math.round(w * 0.42)) });
  a.getPanel('section')?.api.setSize({ height: Math.round(h * 0.32) });
  setOption('mapLock', true); // surveying in the cave: the map must not turn under the pen or a gloved finger
  refreshOpen();
}

/** The height of the workspace, for sizing panels as a share of it. */
function el0Height(): number {
  return document.querySelector('.workspace')?.clientHeight ?? window.innerHeight;
}

/** The width of the workspace, for sizing panels as a share of it. */
function el0Width(): number {
  return document.querySelector('.workspace')?.clientWidth ?? window.innerWidth;
}
