// Where the profile on screen goes: its ends, the stations between that settle the way, and the profiles people make.
// A station for any of these is typed, or clicked in the Map or the Profile while one is asked for.
import { cave, changed, stationTaker } from './cave.svelte';
import { engine, type RunInfo } from './engine';
import { setPlacement } from './placing';

export type RoutePart = 'first' | 'last' | 'through';

export const route = $state<{ asking: RoutePart | ''; message: string }>({ asking: '', message: '' });

/** What a profile is called: its name, or the survey's key. */
export const profileName = (r: RunInfo | undefined, key = ''): string => r?.name || r?.key || key;

/** Saves what `edit` did, or says why it was refused. */
function settle(result: string): boolean {
  const ok = !result.startsWith('error');
  route.message = ok ? '' : result.replace(/^error:\s*/, '');
  if (ok) changed();
  return ok;
}

/** Stops asking for a station. */
export function endAsking() {
  if (!route.asking) return;
  route.asking = '';
  stationTaker.take = null;
  setPlacement(null);
}

/** Asks for a station: the next one clicked is it. Asking for the same part again stops. */
export function askFor(part: RoutePart) {
  const again = route.asking === part;
  endAsking();
  route.message = '';
  if (again) return;
  route.asking = part;
  stationTaker.take = (id) => {
    if (moveProfile(part, id)) endAsking();
  };
  setPlacement(endAsking);
}

/** Moves an end, holds the profile to a station, lets one go, or turns it round. */
export const moveProfile = (what: RoutePart | 'without' | 'turn', station = ''): boolean => settle(engine.profileMove(cave.run, what, station));

/** The station a person typed for the part asked for, by its name. */
export function typedStation(part: RoutePart, name: string): boolean {
  const want = name.trim().toLowerCase();
  const id = engine.scene(cave.adjusted, '{}').stations.find((s) => s.label.toLowerCase() === want)?.id;
  if (!id) {
    route.message = `There is no station ${name.trim()}.`;
    return false;
  }
  const ok = moveProfile(part, id);
  if (ok) endAsking();
  return ok;
}

/** Puts a survey's own profile back to finding its ends. */
export function automaticEnds() {
  endAsking();
  settle(engine.profileSetStops(cave.run, []));
}

/** The first "Profile N" not taken. */
export function freeName(taken: string[]): string {
  for (let n = 1; ; n++) if (!taken.includes(`Profile ${n}`)) return `Profile ${n}`;
}

/** Makes a profile that goes where the one on screen does, shows it, and asks where it ends. */
export function newProfile() {
  endAsking();
  const stops = engine.profileBand(cave.run, cave.adjusted)?.stops ?? [];
  const key = engine.profileAdd(freeName(engine.profileRuns(cave.adjusted).map((r) => r.name ?? '')), stops.map((s) => s.id));
  if (!settle(key)) return;
  cave.run = key;
  askFor('last');
}

/** Renames the profile on screen. */
export const renameProfile = (name: string): boolean => settle(engine.profileRename(cave.run, name));

/** Deletes the profile on screen; Undo in the Profile brings it back. */
export function deleteProfile() {
  endAsking();
  settle(engine.profileRemove(cave.run));
}
