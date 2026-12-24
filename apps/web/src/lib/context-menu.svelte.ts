// The right-click menu: one menu for the whole app. Whatever was pressed on (a drawn line, a station,
// empty space in a view, a row of the notebook or the station table) opens it with its own list of
// what can be done there; `context-items.ts` builds the lists the views share.

/** One line of the menu: an action, a heading naming what was pressed on, or a separator. */
/** `checked`: a switch in the menu, drawn with a tick when on. `items`: a submenu, opened beside its line. */
export type MenuEntry =
  | { label: string; run: () => void; disabled?: boolean; danger?: boolean; keys?: string; checked?: boolean }
  | { label: string; items: MenuEntry[]; disabled?: boolean }
  | { heading: string }
  | 'separator';

/** True for a line that does something (an action, or a submenu holding one). */
export const actionable = (it: MenuEntry): boolean =>
  it !== 'separator' && ('run' in it || ('items' in it && !it.disabled && it.items.some(actionable)));

export const contextMenu = $state({ open: false, x: 0, y: 0, items: [] as MenuEntry[] });

/** Opens the menu at the screen point with `items` (separators at either end or doubled are dropped). Nothing opens for an empty list. */
export function openContextMenu(x: number, y: number, items: MenuEntry[]) {
  const tidy: MenuEntry[] = [];
  for (const it of items) if (it !== 'separator' || (tidy.length && tidy[tidy.length - 1] !== 'separator')) tidy.push(it);
  while (tidy[tidy.length - 1] === 'separator') tidy.pop();
  if (!tidy.some(actionable)) return;
  contextMenu.x = x;
  contextMenu.y = y;
  contextMenu.items = tidy;
  contextMenu.open = true;
}

export function closeContextMenu() {
  contextMenu.open = false;
}

/**
 * A right click that nothing in the app answered: the browser's own page menu (Back, Reload, Inspect…) would open,
 * which a desktop app never shows. It is kept off everywhere except where it does something here: in a text field
 * (Cut, Copy, Paste, spelling), on text the person has selected (Copy, Look up), or with Shift held (a way back to
 * the browser's menu when it is wanted, e.g. to inspect the page).
 */
export function suppressPageMenu(e: MouseEvent) {
  if (e.defaultPrevented || e.shiftKey) return;
  const el = e.target instanceof Element ? e.target : null;
  if (el?.closest('textarea, [contenteditable=""], [contenteditable="true"], [contenteditable="plaintext-only"]')) return;
  const input = el?.closest('input');
  if (input && !['button', 'checkbox', 'radio', 'range', 'color', 'file', 'submit', 'reset', 'image'].includes(input.type)) return;
  const sel = typeof getSelection === 'function' ? getSelection() : null;
  if (sel && !sel.isCollapsed && sel.toString().trim() && el && sel.containsNode(el, true)) return;
  e.preventDefault();
}

/** How a shortcut reads on this computer: ⌘ on a Mac, Ctrl elsewhere. */
export const shortcut = (key: string, shift = false): string => {
  const mac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform);
  return mac ? `${shift ? '⇧' : ''}⌘${key}` : `Ctrl+${shift ? 'Shift+' : ''}${key}`;
};
