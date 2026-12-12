// Walls from clips (spec 2026-12-12-clip-lidar, Decisions 2-6): asked for at a station (right-click a clip's cloud or
// its station, or the `draw.clip-walls` function with a station picked), it opens a contextual ribbon tab. While it is
// open every loaded clip at that station is cut together into wall guides for the Map, Profile and Cross Section: worked
// out again whenever the options or the cave change, never stored. Picks in those views snap to them, and "Make wall
// lines" turns them into authored wall lines, one undo step in each panel's own history. After Done the station's
// guides stay drawn (and snapped to) while the Map menu's "Clip depth points" layer is on, for this session only (the
// stations are kept here, never in the cave). The pure part is clip-walls.ts.

import { cave, changed, clearPick, option } from './cave.svelte';
import { engine, type ClipWalls } from './engine';
import { photos } from './photos.svelte';
import { phoneOptions } from './phone-guides';
import { guidesFor, madeLine, shiftGuides, viewsOf, wallLinesFrom, wallOptions, type Guide, type WallOptions } from './clip-walls';

/** The open Walls from clips: the station (id and label), what the last Make wall lines said, and the stations opened
 *  before whose guides stay while the clip layer is on (this session only); `phone`: the phone's sketchpad opened it
 *  (`followPhone`: plan guides only, no ribbon tab). */
export const clipWalls = $state({ station: '', label: '', message: '', kept: [] as string[], phone: false });

/** The clips with depth tied to a station (by where each is placed, else where it is listed). */
export function clipsAt(station: string): string[] {
  return photos.list.filter((p) => photos.depth[p.id] && (photos.place[p.id]?.station ?? p.station) === station).map((p) => p.id);
}

/** The station's label, from a clip tied to it ('' when none is). */
const labelOf = (station: string): string => photos.list.find((p) => p.station === station)?.station_label ?? '';

/** Opens Walls from clips at a station. Answers '' when it opened, else why not. */
export function openClipWalls(station: string, label = ''): string {
  const name = label || labelOf(station) || 'that station';
  if (!clipsAt(station).length) return `No clip with depth is tied to ${name}.`;
  cave.tool = ''; // a running tool is put down: the tab takes the ribbon's context
  clearPick();
  clipWalls.station = station;
  clipWalls.label = name;
  clipWalls.phone = false;
  cave.station = station; // the Cross Section shows the station whose walls are cut
  clipWalls.message = '';
  return '';
}

/** Done (or Escape): the tab closes; the station's guides stay while the clip layer is on. */
export function closeClipWalls() {
  if (clipWalls.station && !clipWalls.kept.includes(clipWalls.station)) clipWalls.kept = [...clipWalls.kept, clipWalls.station];
  clipWalls.station = '';
  clipWalls.label = '';
  clipWalls.message = '';
  clipWalls.phone = false;
}

/** The phone's sketchpad (spec Decision 7): shows the plan guides of `station` ('' clears the ones it showed). Unlike
 *  `openClipWalls` it leaves the armed tool alone, so a wall can be drawn along the guides while the survey moves on. */
export function followPhone(station: string) {
  if (!station) {
    if (!clipWalls.phone) return;
    clipWalls.station = ''; // not kept: the guides follow the survey on, and go when it has none
    clipWalls.label = '';
    clipWalls.message = '';
    clipWalls.phone = false;
    return;
  }
  if (clipWalls.station === station && clipWalls.phone) return;
  clipWalls.station = station;
  clipWalls.label = labelOf(station) || 'that station';
  clipWalls.message = '';
  clipWalls.phone = true;
}

/** The options as they stand. */
export const currentOptions = (): WallOptions => (clipWalls.phone ? phoneOptions(wallOptions(option)) : wallOptions(option));

const cached = new Map<string, { key: string; walls: ClipWalls | null }>();

/** The guides at a station for the options now (null: no points), worked out once per change. */
function wallsAt(station: string): ClipWalls | null {
  if (!station) return null;
  const o = currentOptions();
  const clips = clipsAt(station);
  const key = JSON.stringify([o.height, o.thickness, viewsOf(o), clips, cave.version]);
  const hit = cached.get(station);
  if (hit?.key === key) return hit.walls;
  let walls: ClipWalls | null = null;
  try {
    walls = clips.length && viewsOf(o).length ? engine.stationClipWalls(station, o.height, o.thickness, viewsOf(o)) : null;
  } catch {
    walls = null; // the engine is not loaded yet
  }
  if (cached.size > 32) cached.clear();
  cached.set(station, { key, walls });
  return walls;
}

/** The guides at the open station (null: none open, or no points). */
export const currentWalls = (): ClipWalls | null => wallsAt(clipWalls.station);

/** The guides each panel shows now (the Profile's for the run it shows), and whether picks snap to them. */
export function shownGuides(): { plan: Guide[]; profile: Guide[]; section: Guide[]; snap: boolean } {
  const o = currentOptions();
  const g = guidesFor(currentWalls(), o, cave.run);
  return { ...g, section: cave.station === clipWalls.station ? g.section : [], snap: o.snap }; // the Section shows another station: none there
}

/** One station's guides as the views draw them. */
export interface GuideSet {
  station: string;
  plan: Guide[];
  profile: Guide[];
  section: Guide[];
  snap: boolean;
}

/** Where a station sits in the Profile band as shown minus where it sits in the adjusted band, or null when the band
 *  does not hold it. The engine cuts in adjusted positions; with adjusted off the guides move with their station. */
function profileShift(station: string): [number, number] | null {
  if (cave.adjusted) return [0, 0];
  try {
    const a = engine.profileAxes(cave.run, true)?.find((x) => x.id === station);
    const b = engine.profileAxes(cave.run, false)?.find((x) => x.id === station);
    return a && b ? [b.s - a.s, b.z - a.z] : null;
  } catch {
    return null;
  }
}

/**
 * Every station's guides to draw now: the open station's, then those of stations opened before (while the Map menu's
 * Clip depth points layer is on). Profile guides are moved with the station when the view shows it unadjusted; the
 * Section's are measured from the station, so they need no move; the Map moves its own (it knows where it draws it).
 */
export function guideSets(): GuideSet[] {
  const o = currentOptions();
  const layer = option('showClipPoints', true);
  const stations = [...(clipWalls.station ? [clipWalls.station] : []), ...(layer ? clipWalls.kept.filter((s) => s !== clipWalls.station) : [])];
  return stations.flatMap((station) => {
    const w = wallsAt(station);
    if (!w) return [];
    const g = guidesFor(w, o, cave.run);
    const d = profileShift(station);
    const profile = d ? shiftGuides(g.profile, d) : [];
    return [{ station, plan: g.plan, profile, section: cave.station === station ? g.section : [], snap: o.snap }];
  });
}

/**
 * Make wall lines: the guides shown become wall lines, map lines of kind `wall` on the Map, profile sketch strokes in
 * the Profile's run and section sketch strokes at the station, each panel's lines one undo step in its own history.
 * The guides are in the adjusted positions (as the engine cuts them), so the lines are anchored from those too.
 * Answers the result line.
 */
export function makeWallLines(): string {
  const station = clipWalls.station;
  if (!station) return '';
  const o = currentOptions();
  // every view's guides at the tab's station, the Section's too even when the Cross Section shows another station: the
  // section door takes the station and the guides are in that station's own section frame
  const lines = wallLinesFrom(guidesFor(currentWalls(), o, cave.run));
  const made = { map: o.plan ? 0 : null, profile: o.profile ? 0 : null, section: o.section ? 0 : null } as { map: number | null; profile: number | null; section: number | null };
  const errors: string[] = [];
  const count = (r: string, view: 'map' | 'profile' | 'section') => {
    if (r === 'ok') made[view] = (made[view] ?? 0) + 1;
    else errors.push(r);
  };
  engine.editGroup(() => {
    for (const l of lines.map) count(engine.addMapLine('wall', l.points, null, l.closed, true), 'map');
    if (cave.run) for (const l of lines.profile) count(engine.addSketch(cave.run, 'wall', l.points, null, l.closed, true), 'profile');
    for (const l of lines.section) count(engine.addSectionSketch(station, 'wall', l.points, null, l.closed, true), 'section');
  });
  if (errors.length) engine.log('error', 'map', `Some wall lines could not be made: ${errors[0]}`);
  const said = madeLine(made, clipWalls.label);
  clipWalls.message = said;
  engine.log('info', 'map', said);
  changed();
  return said;
}
