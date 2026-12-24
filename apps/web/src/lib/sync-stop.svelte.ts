// Sync stops (spec docs/superpowers/specs/2026-12-23-phone-cave-mode-design.md, decision 20): rock and distance break
// any radio link for much of a trip, so the trip plans a stop every 30 minutes (no setting) where every phone is synced.
// The last full sync is when every linked phone held exactly what this one holds (or the trip started); it is kept per
// trip on this device, with the station the survey stood at then.
import { SYNC_STOP_MS, syncDue } from './cave-mode';

const key = (trip: string) => `cavecad.syncStop.${trip}`;

export const syncStop = $state({ trip: '', at: 0, station: '' });

/** Reads this trip's last full sync (a trip never synced counts from now: the entrance copy). */
export function loadSyncStop(trip: string, now = Date.now()): void {
  let kept: { at: number; station: string } | null = null;
  try {
    kept = JSON.parse(localStorage.getItem(key(trip)) ?? 'null');
  } catch {
    kept = null;
  }
  Object.assign(syncStop, { trip, at: kept?.at ?? now, station: kept?.station ?? '' });
  if (!kept) keepSyncStop();
}

function keepSyncStop(): void {
  try {
    localStorage.setItem(key(syncStop.trip), JSON.stringify({ at: syncStop.at, station: syncStop.station }));
  } catch {
    /* the reminder may come early after a restart */
  }
}

/** Every phone is up to date now, the survey standing at `station`. */
export function fullSync(station: string, now = Date.now()): void {
  Object.assign(syncStop, { at: now, station });
  keepSyncStop();
}

/** A sync stop is due (30 minutes since the last full sync). */
export const due = (now: number): boolean => syncDue(syncStop.at, now);

export { SYNC_STOP_MS };
