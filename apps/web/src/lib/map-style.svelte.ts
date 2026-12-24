// The caver's own Map Style presets in this browser (cavecad.styles), following the account like cavecad.aliases
// (`account-sync.svelte.ts` sends this key). The pure rules are in `map-style-presets.ts`.
import { readOwnPresets, upsertOwnPreset, STYLES_KEY, type OwnPreset } from './map-style-presets';

export { STYLES_KEY, type OwnPreset } from './map-style-presets';

function read(): OwnPreset[] {
  try {
    return readOwnPresets(localStorage.getItem(STYLES_KEY));
  } catch {
    return [];
  }
}

/** The caver's own presets, in the order they were saved. */
export const mapStyleStore = $state<{ own: OwnPreset[] }>({ own: read() });

function keep(next: OwnPreset[]) {
  mapStyleStore.own = next;
  try {
    localStorage.setItem(STYLES_KEY, JSON.stringify(next));
  } catch {
    // private window: lasts until the page closes
  }
}

/** Keeps an own preset (one of the same name is replaced). */
export const saveOwnPreset = (p: OwnPreset) => keep(upsertOwnPreset($state.snapshot(mapStyleStore.own) as OwnPreset[], p));

/** What this device sends the account: its own presets, or null when it never had any (which can clear nothing). */
export function stylesForAccount(): OwnPreset[] | null {
  try {
    const t = localStorage.getItem(STYLES_KEY);
    return t === null ? null : readOwnPresets(t);
  } catch {
    return null;
  }
}

/** Takes the account's copy (another device's is newer). Null changes nothing here. */
export function stylesFromAccount(value: unknown): void {
  if (value === null || value === undefined) return;
  keep(readOwnPresets(JSON.stringify(value)));
}
