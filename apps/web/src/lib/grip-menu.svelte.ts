// The little menu that opens when the pointer rests on a grip of the selected line (lib/grips.ts), as in AutoCAD: it
// lists what can be done at that grip, and a click starts it. One menu for the whole app; each view tells it which
// grip the pointer is on (or none) as the pointer moves, and what to do when an item is picked.
import type { GripAction } from './grips.ts';

/** How long the pointer rests on a grip before its menu opens, and how long after leaving before it closes (ms). */
const OPEN_AFTER = 380;
const CLOSE_AFTER = 260;

/** The menu on screen. `x`, `y` are window pixels. */
export const gripMenu = $state<{ open: boolean; x: number; y: number; items: Pick<GripAction, 'id' | 'label' | 'hint'>[] }>({ open: false, x: 0, y: 0, items: [] });

let key = ''; // the grip the menu is open for, or waiting to open for
let pick: ((id: string) => void) | null = null;
let opening = 0;
let closing = 0;
let inside = false; // the pointer is on the menu itself

/**
 * Says which grip the pointer is on. `gripKey` names it (view, line, kind and index) or is '' for none; (`x`, `y`) is
 * the grip on screen in window pixels; `onPick` runs the item chosen. Call on every pointer move over a view.
 */
export function hoverGrip(gripKey: string, x = 0, y = 0, items: GripAction[] = [], onPick: ((id: string) => void) | null = null): void {
  if (gripKey === key) {
    if (gripKey) clearTimeout(closing); // back on the same grip: it stays
    else if (gripMenu.open && !inside && !closing) closing = window.setTimeout(closeGripMenu, CLOSE_AFTER);
    return;
  }
  clearTimeout(opening);
  if (!gripKey) {
    // off the grip: the menu stays a moment, so the pointer can reach it
    key = '';
    if (gripMenu.open && !inside) {
      clearTimeout(closing);
      closing = window.setTimeout(closeGripMenu, CLOSE_AFTER);
    }
    return;
  }
  clearTimeout(closing);
  closing = 0;
  key = gripKey;
  if (!items.length || !onPick) return;
  opening = window.setTimeout(() => {
    pick = onPick;
    gripMenu.items = items.map((i) => ({ id: i.id, label: i.label, hint: i.hint }));
    gripMenu.x = x + 12;
    gripMenu.y = y + 12;
    gripMenu.open = true;
  }, OPEN_AFTER);
}

/** Closes the menu and forgets the grip. */
export function closeGripMenu(): void {
  clearTimeout(opening);
  clearTimeout(closing);
  closing = 0;
  key = '';
  inside = false;
  pick = null;
  gripMenu.open = false;
}

/** The pointer came onto the menu, or left it. */
export function overGripMenu(on: boolean): void {
  inside = on;
  clearTimeout(closing);
  closing = on ? 0 : window.setTimeout(closeGripMenu, CLOSE_AFTER);
}

/** An item was clicked. */
export function pickGripItem(id: string): void {
  const run = pick;
  closeGripMenu();
  run?.(id);
}

/** What a view's line editor gives the menu (lib/line-editor.ts has it). */
interface GripSource {
  hover: (x: number, y: number) => { grip: import('./grips.ts').Grip; key: string; items: GripAction[] } | null;
  act: (action: string, grip: import('./grips.ts').Grip, x: number, y: number) => void;
}

/**
 * A flat pane's pointer moved with nothing pressed: tells the menu which of the selected line's grips it is on.
 * `view` names the pane, `rect` is its canvas on screen. The item picked acts where the grip is.
 */
export function paneGripHover(view: string, editor: GripSource, e: PointerEvent, rect: DOMRect): void {
  if (e.pointerType === 'touch' || e.buttons) return hoverGrip('');
  const x = e.clientX - rect.left;
  const y = e.clientY - rect.top;
  const h = editor.hover(x, y);
  if (!h) return hoverGrip('');
  const gx = h.grip.at[0];
  const gy = h.grip.at[1];
  hoverGrip(`${view}:${h.key}`, rect.left + gx, rect.top + gy, h.items, (id) => editor.act(id, h.grip, gx, gy));
}
