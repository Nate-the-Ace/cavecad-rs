// The last sync's one line and its Details (lib/handoff-flow.ts sets them; components/SyncDetails.svelte shows the line
// with a Details link on desktop and web, Settings > Cave on the phone). Only for this session: nothing is stored.
// `bringIn`: the line offers "Bring it into <name>…" (a same-name cave was added as its own); `undo`: the shelf id of a
// cave just brought into, whose line offers Undo (lib/bring-in.svelte.ts).
export const lastSync = $state({
  message: '',
  details: [] as string[],
  shown: false,
  open: false,
  bringIn: null as { copyId: string; into: string; name: string } | null,
  undo: '',
});

/** A sync (or a bring-in) went through: its line and Details are shown (the Details sheet stays closed until asked for). */
export function noteSync(r: { message: string; details?: string[]; bringIn?: { copyId: string; into: string; name: string }; undo?: string }): void {
  lastSync.message = r.message;
  lastSync.details = r.details ?? [];
  lastSync.bringIn = r.bringIn ?? null;
  lastSync.undo = r.undo ?? '';
  lastSync.shown = true;
  lastSync.open = false;
}
