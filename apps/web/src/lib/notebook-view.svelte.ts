// The Notebook's view state and trip actions its contextual tab shares with the panel (spec 2026-12-23-panel-tabs).
import { cave, changed } from './cave.svelte';
import { engine } from './engine';
import { openTripSheet } from './trip-sheet.svelte';
import { deleteTripAsked } from './trip-actions';

/** Per trip: Backsights switched on by hand for a trip that has none yet; `has`: the trip on the Notebook's page already
 *  has backsights (they show anyway), with `hasTrip` the trip that was said of; `message`: a refusal from the tab for the
 *  panel's message line ('' when none). */
export const notebookView = $state<{ backsightsSet: Record<string, boolean>; has: boolean; hasTrip: string; message: string }>({ backsightsSet: {}, has: false, hasTrip: '', message: '' });

/** Whether `trip` is known to have backsights already (the Notebook's page on it says so). */
export const tripHasBacksights = (trip: string): boolean => notebookView.has && notebookView.hasTrip === trip;

/** Whether the Notebook shows backsight columns for `trip`. */
export const backsightsOn = (trip: string): boolean => tripHasBacksights(trip) || (notebookView.backsightsSet[trip] ?? false);

/** Starts a new trip, turns the Notebook to it and opens its sheet. `ok` or `error: ...`. */
export function newTrip(): string {
  const r = engine.notebookNewTrip(`Trip ${engine.notebookTrips().length + 1}`);
  if (r.startsWith('error')) return r;
  cave.trip = r;
  changed();
  openTripSheet(r);
  return 'ok';
}

/** Deletes the trip on screen with everything it owns, after a confirm that says what goes. One undo step. `ok` or `error: ...`. */
export async function deleteTrip(): Promise<string> {
  return (await deleteTripAsked(cave.trip)) || 'ok';
}
