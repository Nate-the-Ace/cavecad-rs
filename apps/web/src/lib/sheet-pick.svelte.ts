// What is picked on a sheet in the Sheet panel (Map Style redirect R4): drawn lines, symbols and words, to set their own
// Look. It is ONE pick of kind `sheetlines` (id: the sheet, '' for the quick sheet), so the ribbon gives it its own tab
// "Picked on sheet" (`lib/inspectors.ts`, `components/SheetPickTab.svelte`) holding only the registry's Look group and Done;
// the line ids are kept here. Anything else picked (or nothing) means nothing is picked on the sheet.

import { cave, changed, clearPick, setPick } from './cave.svelte';
import { engine } from './engine';
import { parseItemLook } from './item-look';
import { ownLookParts } from './layer-props';
import type { LookPart } from './style-props';

const state = $state({ ids: [] as string[], copying: false });

/** The ids of the lines picked on the sheet (none unless the pick is a sheet pick). */
export function sheetPicked(): string[] {
  return cave.pick.kind === 'sheetlines' ? state.ids : [];
}

/** A click on a line on `sheet`: plain picks it alone; with Ctrl/⌘ it is added, or taken out when already picked. */
export function pickOnSheet(sheet: string, id: string, toggle: boolean) {
  const now = cave.pick.kind === 'sheetlines' && cave.pick.id === sheet ? state.ids : [];
  const next = !toggle ? [id] : now.includes(id) ? now.filter((x) => x !== id) : [...now, id];
  if (!next.length) return clearSheetPick();
  state.ids = next;
  if (cave.pick.kind !== 'sheetlines' || cave.pick.id !== sheet) setPick('sheetlines', sheet);
}

/** Whether Copy look is on (spec K1): each click on a line, symbol or word on the sheet then takes the picked item's look. */
export function copyingLook(): boolean {
  return state.copying && sheetPicked().length > 0;
}

/** Turns Copy look on or off (the toggle, or Escape). */
export function setCopyingLook(on: boolean) {
  state.copying = on && sheetPicked().length > 0;
}

/** Copy look: gives `id` the first picked item's own look, one undo step in `sheets`. False when nothing was copied. */
export function pasteLookOn(id: string): boolean {
  const from = sheetPicked()[0];
  if (!from || !id || id === from) return false;
  const r = engine.copyItemLook(from, [id]);
  if (r !== 'ok') {
    engine.log('warn', 'sheet', r);
    return false;
  }
  changed();
  return true;
}

/** Use for layer (spec K2, layers since 2026-12-23): the first picked item's own look becomes its layer's look, and the
 *  item goes back to following its layer; one undo step (in Layers for the layer, in Sheets for the item). */
export function lookToLayer() {
  const id = sheetPicked()[0];
  if (!id) return;
  const layer = engine.layersOf([id])[0];
  const parts = ownLookParts(parseItemLook(engine.lineInfo(id)?.look));
  if (!layer || !parts.length) return;
  const errors = engine.editGroup(() => {
    const out = parts.map(([p, v]) => engine.layerSet(layer, p, v)).filter((r) => r.startsWith('error'));
    if (!out.length) for (const [p] of parts) engine.setLineLookIn('sheets', id, p as LookPart, '');
    return out;
  });
  for (const r of errors) engine.log('warn', 'sheet', r);
  changed();
}

/** Lets go of what is picked on the sheet (Done, Escape, a click on empty paper). */
export function clearSheetPick() {
  state.copying = false;
  state.ids = [];
  if (cave.pick.kind === 'sheetlines') clearPick();
}
