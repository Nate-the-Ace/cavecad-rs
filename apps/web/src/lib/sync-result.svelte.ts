// The last sync's one line and its Details (lib/handoff-flow.ts sets them; components/SyncDetails.svelte shows the line
// with a Details link on desktop and web, Settings > Cave on the phone). Only for this session: nothing is stored.
export const lastSync = $state({ message: '', details: [] as string[], shown: false, open: false });

/** A sync went through: its line and Details are shown (the Details sheet stays closed until asked for). */
export function noteSync(r: { message: string; details?: string[] }): void {
  lastSync.message = r.message;
  lastSync.details = r.details ?? [];
  lastSync.shown = true;
  lastSync.open = false;
}
