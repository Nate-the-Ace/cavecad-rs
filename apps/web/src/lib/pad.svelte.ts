// The iPad app's jobs (spec 2026-12-31-ipad-app-scope-design): the shelf picks a cave and a job, the job fills the screen,
// and Caves goes back to the shelf with the same cave picked. A trip is the in-cave screen (lib/pad-cave.svelte.ts).
import { armTool } from './cave.svelte';
import { leaveCave } from './pad-cave.svelte';
import { shelf } from './shelf.svelte';

/** What an iPad does with a cave out of a trip. */
export type PadJob = 'draw' | 'scans' | 'notebook';

export const pad = $state({
  /** The job on screen, or '' on the shelf and on a trip. */
  job: '' as '' | PadJob,
});

/** Back to the shelf, from a job or a trip. */
export function toShelf(): void {
  armTool('');
  shelf.open = true; // first: it covers the change
  pad.job = '';
  leaveCave();
}
