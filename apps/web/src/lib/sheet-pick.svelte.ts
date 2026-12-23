// What is picked on a sheet in the Sheet panel (Map Style redirect R4): drawn lines, symbols and words, to set their own
// Look. It is ONE pick of kind `sheetlines` (id: the sheet, '' for the quick sheet), so the ribbon gives it its own tab
// "Picked on sheet" (`lib/inspectors.ts`, `components/SheetPickTab.svelte`) holding only the registry's Look group and Done;
// the line ids are kept here. Anything else picked (or nothing) means nothing is picked on the sheet.

import { cave, clearPick, setPick } from './cave.svelte';
import { loadSubjects, type AnySubject } from './property-defs';

const state = $state({ ids: [] as string[] });

/** The ids of the lines picked on the sheet (none unless the pick is a sheet pick). */
export function sheetPicked(): string[] {
  return cave.pick.kind === 'sheetlines' ? state.ids : [];
}

/** What is picked on the sheet as the property registry reads it, marked as picked on the sheet (`source: 'sheet'`) so
 * its Look applies (lib/style-props.ts). The phone's settings strip draws these with CommonProps. */
export function sheetPickSubjects(): AnySubject[] {
  return loadSubjects({ drawn: sheetPicked() }).map((s) => ({ ...s, source: 'sheet' as const }));
}

/** A click on a line on `sheet`: plain picks it alone; with Ctrl/⌘ it is added, or taken out when already picked. */
export function pickOnSheet(sheet: string, id: string, toggle: boolean) {
  const now = cave.pick.kind === 'sheetlines' && cave.pick.id === sheet ? state.ids : [];
  const next = !toggle ? [id] : now.includes(id) ? now.filter((x) => x !== id) : [...now, id];
  if (!next.length) return clearSheetPick();
  state.ids = next;
  if (cave.pick.kind !== 'sheetlines' || cave.pick.id !== sheet) setPick('sheetlines', sheet);
}

/** Lets go of what is picked on the sheet (Done, Escape, a click on empty paper). */
export function clearSheetPick() {
  state.ids = [];
  if (cave.pick.kind === 'sheetlines') clearPick();
}
