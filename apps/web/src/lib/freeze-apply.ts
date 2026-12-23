// Freeze and Thaw all, applied: the ribbon's buttons and the functions a shortcut runs. The rule is in lib/freeze.ts.
import { cave, clearPick, filter, selectIds, selectedIds, setShown } from './cave.svelte';
import { engine } from './engine';
import { ViewHistory, freezeKeys } from './freeze';
import { setViewUndo } from './engine';

// Freeze and Thaw all are undone and redone through the same Undo and Redo as edits (lib/engine.ts asks here first).
const history = new ViewHistory();
const show = (hidden: string[] | null): boolean => {
  if (!hidden) return false;
  filter.hiddenTypes = hidden;
  cave.version += 1; // the panels redraw
  return true;
};
setViewUndo({
  undo: () => show(history.undo(engine.revision())),
  redo: () => show(history.redo(engine.revision())),
  can: () => ({ undo: history.canUndo(engine.revision()), redo: history.canRedo(engine.revision()) }),
});

/** The type keys Freeze would switch off for what is selected now. */
export function frozenBySelection(): string[] {
  return freezeKeys(selectedIds().map((id) => engine.lineInfo(id)?.kind), cave.picks);
}

/**
 * Hides everything of the selected things' types, in every view (the Map menu's tick boxes show them off). The
 * selection is dropped: what cannot be seen is not left selected. Returns the keys switched off (none: nothing to freeze).
 */
export function applyFreeze(): string[] {
  const keys = frozenBySelection().filter((k) => !filter.hiddenTypes.includes(k));
  if (!keys.length) return [];
  const before = [...filter.hiddenTypes];
  for (const k of keys) setShown('types', k, false);
  history.record(before, filter.hiddenTypes, engine.revision());
  selectIds([]);
  clearPick();
  const names = new Map(engine.palette().map((p) => [p.key, p.label]));
  engine.log('info', 'view', `Frozen (hidden): ${keys.map((k) => names.get(k) ?? k).join(', ')}. Undo, Thaw all, or its tick box in the Show list brings it back.`);
  return keys;
}

/** True while any type is frozen. */
export const anyFrozen = (): boolean => filter.hiddenTypes.length > 0;

/** Shows every type again (trips hidden in the Map menu stay as they are). */
export function thawAll(): void {
  if (!filter.hiddenTypes.length) return;
  history.record(filter.hiddenTypes, [], engine.revision());
  filter.hiddenTypes = [];
  cave.version += 1; // the panels redraw with everything back
}
