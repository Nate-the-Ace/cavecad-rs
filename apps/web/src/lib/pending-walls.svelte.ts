// L R U D in any order (Nathan, 2026-12-23: "data comes from the other surveyors out of order, so I need to be able to
// enter ANY shot data in ANY order"). A station's walls are kept on the shot that arrives at it (cave_draw walls_source),
// so a station the survey has not reached yet has nowhere to hold them: they wait here, on this device, by the station's
// name, and are written as soon as a station of that name can take them (the survey reaching it, or a sync bringing it).
import { engine, type StationWalls } from './engine';
import { changed } from './cave.svelte';
import type { Side } from './notebook';

const KEY = 'cavecad.pendingWalls';
type Partial4 = Partial<Record<Side, number | null>>;

function load(): Record<string, Partial4> {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? '{}');
    return v && typeof v === 'object' ? v : {};
  } catch {
    return {};
  }
}

/** Walls typed for stations that cannot hold them yet, by name (lower case). */
export const pendingWalls = $state<{ by: Record<string, Partial4> }>({ by: load() });

function keep(): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(pendingWalls.by));
  } catch {
    /* they last until the app closes */
  }
}

const key = (label: string) => label.trim().toLowerCase();

/** The station named `label` and the walls it holds now (null when it cannot hold walls yet). */
export function stationOf(label: string): { id: string; walls: StationWalls | null } | null {
  const k = key(label);
  if (!k) return null;
  try {
    const row = engine.stationRows(false).find((r) => r.station.trim().toLowerCase() === k);
    if (!row) return null;
    return { id: row.id, walls: engine.stationDetail(row.id, false)?.walls ?? null };
  } catch {
    return null;
  }
}

/** The walls shown for `label`: what the station holds, with what waits here on top; `waiting` when any wait. */
export function wallsFor(label: string): { walls: Record<Side, number | null>; waiting: boolean } {
  const st = stationOf(label);
  const held = st?.walls;
  const wait = pendingWalls.by[key(label)] ?? {};
  const pick = (s: Side) => (s in wait ? (wait[s] ?? null) : (held?.[s] ?? null));
  return { walls: { left: pick('left'), right: pick('right'), up: pick('up'), down: pick('down') }, waiting: Object.keys(wait).length > 0 };
}

/** A side read once: the old near reading goes, and so does an old open passage once a length is read (else it reads `2.5/P`). */
function single(side: Side, value: number | null): Partial<StationWalls> {
  return { [`${side}_near`]: null, ...(value === null ? {} : { [`${side}_open`]: false }) };
}

/** Sets one wall of the station named `label` (metres, null to clear): written now when the station can hold it, else kept until it can. */
export function setWall(label: string, side: Side, value: number | null): void {
  const k = key(label);
  if (!k) return;
  const st = stationOf(label);
  if (st?.walls) {
    const r = engine.setStationWalls(st.id, { ...st.walls, [side]: value, ...single(side, value) });
    if (!r.startsWith('error')) {
      const wait = pendingWalls.by[k];
      if (wait && side in wait) {
        delete wait[side];
        if (!Object.keys(wait).length) delete pendingWalls.by[k];
        keep();
      }
      changed();
      return;
    }
  }
  pendingWalls.by = { ...pendingWalls.by, [k]: { ...(pendingWalls.by[k] ?? {}), [side]: value } };
  keep();
}

/** Writes every waiting wall whose station can hold it now (after a shot, an undo, a sync). True when any was written. */
export function flushWalls(): boolean {
  let wrote = false;
  for (const [k, wait] of Object.entries(pendingWalls.by)) {
    const st = stationOf(k);
    if (!st?.walls) continue;
    const near = Object.assign({}, ...Object.entries(wait).map(([s, v]) => single(s as Side, v ?? null)));
    const r = engine.setStationWalls(st.id, { ...st.walls, ...wait, ...near });
    if (r.startsWith('error')) continue;
    delete pendingWalls.by[k];
    wrote = true;
  }
  if (wrote) {
    pendingWalls.by = { ...pendingWalls.by };
    keep();
    changed();
  }
  return wrote;
}
