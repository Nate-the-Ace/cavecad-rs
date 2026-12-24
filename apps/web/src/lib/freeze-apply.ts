// Freeze and Thaw all, applied: the ribbon's buttons and the functions a shortcut runs. Since layers (spec
// 2026-12-23-layers-design), Freeze hides the layers of what is selected and Thaw all shows every layer and trip again,
// each one step in the `layers` history (Undo in the Layers tab, or Ctrl/Cmd+Z in the Layers panel, takes it back).
import { clearPick, selectIds } from './cave.svelte';
import { engine } from './engine';
import { edit, layersData, pickedLayers, readLayers } from './layers.svelte';

/** The layers Freeze would hide for what is selected now (those still shown). */
export function frozenBySelection(): string[] {
  const shown = new Set(layersData().rows.filter((r) => r.show).map((r) => r.id));
  return pickedLayers().filter((l) => shown.has(l));
}

/**
 * Hides the layers of the selected things, in every view, one step in `layers`. The selection is dropped: what cannot
 * be seen is not left selected. Returns the layers hidden (none: nothing to freeze).
 */
export function applyFreeze(): string[] {
  const ids = frozenBySelection();
  if (!ids.length) return [];
  const names = new Map(layersData().rows.map((r) => [r.id, r.full || r.name]));
  edit(() => ids.map((id) => engine.layerSet(id, 'show', '0')));
  selectIds([]);
  clearPick();
  engine.log('info', 'layers', `Frozen (hidden): ${ids.map((id) => names.get(id) ?? id).join(', ')}. Undo, Thaw all, or the Layers panel brings it back.`);
  return ids;
}

/** True while any layer or trip is hidden. */
export function anyFrozen(): boolean {
  const d = layersData();
  return d.rows.some((r) => !r.show) || d.trips.some((t) => !t.show);
}

/** Shows every layer and trip again, one step in `layers`. */
export function thawAll(): void {
  const d = readLayers();
  edit(() => [
    ...d.rows.filter((r) => !r.show).map((r) => engine.layerSet(r.id, 'show', '1')),
    ...d.trips.filter((t) => !t.show).map((t) => engine.tripSwitch(t.id, 'show', true)),
  ]);
}
