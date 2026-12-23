// How the tour finds and drives the real screen. Targets are `data-tour` names (see lib/tour.ts) or `panel:<title>`.
import { cave, clearPick, selectIds } from './cave.svelte';
import { shelf } from './shelf.svelte';
import { showPanel } from './workspace.svelte';
import type { CompleteName, SetupName } from './tour';

/**
 * True for an element the person can see: it has boxes (position:fixed elements have no offsetParent, so ask for those), is not
 * `visibility:hidden`, and is not inside an `aria-hidden` or `inert` branch. The ribbon keeps an unseen, inert copy of every
 * group to measure it; its buttons carry the same `data-tour` names and sit on top of the real ones, so they must never match.
 */
export const shown = (e: Element | null): e is HTMLElement =>
  !!e && (e as HTMLElement).getClientRects().length > 0 && getComputedStyle(e).visibility !== 'hidden' && !e.closest('[inert], [aria-hidden="true"]');

/** The dock tab of the panel titled `title`; the Map's tab adds the open cave's name ("Map - Pitfall Cave"). */
const dockTab = (title: string) =>
  [...document.querySelectorAll<HTMLElement>('.dv-tab')].find((t) => {
    const text = t.textContent?.trim() ?? '';
    return text === title || text.startsWith(`${title} - `);
  });

/** The element a step points at, or null when it is not on screen right now. */
export function find(target: string): HTMLElement | null {
  if (target.startsWith('panel:')) {
    const title = target.slice('panel:'.length);
    const tab = dockTab(title);
    const group = tab?.closest('.dv-groupview') as HTMLElement | null;
    return shown(group) ? group : null;
  }
  return [...document.querySelectorAll<HTMLElement>(`[data-tour="${target}"]`)].find(shown) ?? null;
}

/** Presses the element a step points at (a no-op when it is not there). */
export const click = (target: string) => find(target)?.click();

/** True when the Wall tool is already out on the ribbon (a wide ribbon shows the Linework tools without a menu). */
export const wallVisible = () => !!find('tool-Wall');

/** Puts the screen in the state a step needs. */
export function runSetup(name: SetupName) {
  switch (name) {
    case 'openShelf':
      shelf.open = true; // directly, not through the ribbon's Caves button: a selection or a running tool hides the Home tab
      break;
    case 'drawTab':
      // a running tool (Wall, a symbol) pins its own ribbon tab and hides this one's buttons: put it down first, then show Draw
      click('tool-Done');
      setTimeout(() => click('tab-Draw'), 80);
      break;
    case 'homeTab':
      // a selection pins the ribbon's contextual tab: clear it first, or the Home tab cannot be shown
      runSetup('clearSelection');
      click('tab-Home');
      break;
    case 'clearSelection':
      clearPick();
      selectIds([]);
      click('tool-Done'); // and put any armed tool down: nothing can be picked while one is armed
      break;
    case 'endCommand':
      click('tool-Done'); // a running command (the Wall tool) has a Done button; it shows its own ribbon tab and hides the others
      break;
    case 'showMap':
      showPanel('map'); // its ribbon tab comes forward with it, even when the Map was already the active panel
      break;
    case 'showNotebook':
      click('tool-Done'); // coming Back from drawing: a running tool would keep its own ribbon tab up
      showPanel('notebook');
      break;
    case 'showScans':
      showPanel('scans');
      break;
    case 'showProfile':
      showPanel('profile');
      break;
    case 'openLinework':
      click('tool-Done'); // coming Back from drawing: the Wall tool may still be running
      setTimeout(() => click('tab-Draw'), 80);
      setTimeout(() => {
        if (!wallVisible()) click('group-Linework');
      }, 220);
      break;
  }
}

/** Whether a self-completing step's condition holds right now. */
export function complete(name: CompleteName): boolean {
  const ctx = find('tab-context')?.textContent?.trim() ?? '';
  // two or more objects of any kind: every object has a Note, so any mix shares at least that
  if (name === 'multiSelected') return cave.picks.length + (cave.selected ? 1 : 0) + cave.also.length >= 2;
  if (name === 'symbolArmed') return ctx !== '' && !/^Selection/.test(ctx); // an armed symbol shows its own tab
  return false;
}

// The dock panels the tour points at (by the title on their tab) and their ids in workspace.svelte.ts.
const PANEL_IDS: Record<string, string> = { Map: 'map', Notebook: 'notebook', Symbols: 'symbols', Profile: 'profile', Scans: 'scans' };
let lastActivate = 0;

/**
 * Makes a dock panel the one showing in its group: a group can hold several panels as tabs (Console, Symbols, Stations, Notebook),
 * so pointing at the group is not enough. Opens the panel if it has been closed. Slow on purpose (once per half second): it is
 * called every frame while a step is up.
 */
export function ensurePanel(title: string) {
  if (Date.now() - lastActivate < 500) return;
  const tab = dockTab(title);
  if (!tab) {
    const id = PANEL_IDS[title];
    if (id) {
      lastActivate = Date.now();
      showPanel(id);
    }
    return;
  }
  if (!tab.classList.contains('dv-active-tab')) {
    lastActivate = Date.now();
    for (const type of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click']) tab.dispatchEvent(new MouseEvent(type, { bubbles: true, cancelable: true, view: window }));
  }
}

let lastTab = 0;

/** Switches the ribbon to the tab `target` names if it is not the one showing (a ribbon tab button has the `on` class when active). */
export function ensureTabShowing(target: string) {
  if (Date.now() - lastTab < 400) return;
  const tab = find(target);
  if (tab && !tab.classList.contains('on')) {
    lastTab = Date.now();
    tab.click();
  }
}
