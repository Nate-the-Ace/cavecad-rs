// What a trip's Delete does, from the Notebook's bin button and from a picked trip's Actions (spec
// 2026-12-14-trips-scans-registry decision 29): a confirm that says what goes, then one undo step in the Notebook.
import { ask } from './ask';
import { cave, changed, clearPick } from './cave.svelte';
import { engine } from './engine';

/** Deletes `trip` with everything it owns after a confirm. `ok`, '' (not asked, or the person said no), or `error: ...`. */
export async function deleteTripAsked(trip: string): Promise<string> {
  const trips = engine.notebookTrips();
  const t = trips.find((x) => x.id === trip);
  if (!t || trips.length < 2) return '';
  const n = engine.notebookTripRemoval(t.id);
  if (!n) return '';
  const nouns = `${n.shots} shot${n.shots === 1 ? '' : 's'}, ${n.stations} station${n.stations === 1 ? '' : 's'} and ${n.drawn} drawn item${n.drawn === 1 ? '' : 's'}`;
  if (!await ask(`Delete “${t.name || 'Untitled trip'}”? This removes ${nouns}. Undo brings it back.`)) return '';
  const next = trips[t.index - 1]?.id ?? trips[t.index + 1]?.id ?? '';
  const r = engine.notebookRemoveTrip(t.id);
  if (r !== 'ok') return r;
  if (cave.trip === t.id) cave.trip = next;
  if (cave.picks.some((p) => p.kind === 'trip' && p.id === t.id)) clearPick();
  changed();
  return 'ok';
}
