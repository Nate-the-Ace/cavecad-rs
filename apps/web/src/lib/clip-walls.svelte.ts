// Walls from clips (spec 2026-12-12-clip-lidar, Decisions 2-6): asked for at a station (right-click a clip's cloud or
// its station, or the `draw.clip-walls` function with a station picked), it opens a contextual ribbon tab. While it is
// open every loaded clip at that station is cut together into wall guides for the Map, Profile and Cross Section: worked
// out again whenever the options or the cave change, never stored. Picks in those views snap to them, and "Make wall
// lines" turns them into authored wall lines, one undo step in each panel's own history. The pure part is clip-walls.ts.

import { cave, changed, clearPick, option } from './cave.svelte';
import { engine, type ClipWalls } from './engine';
import { photos } from './photos.svelte';
import { guidesFor, madeLine, viewsOf, wallLinesFrom, wallOptions, type Guide, type WallOptions } from './clip-walls';

/** The open Walls from clips: the station (id and label), and what the last Make wall lines said. */
export const clipWalls = $state({ station: '', label: '', message: '' });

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
  cave.station = station; // the Cross Section shows the station whose walls are cut
  clipWalls.message = '';
  return '';
}

/** Done (or Escape): the tab closes and the guides go. */
export function closeClipWalls() {
  clipWalls.station = '';
  clipWalls.label = '';
  clipWalls.message = '';
}

/** The options as they stand. */
export const currentOptions = (): WallOptions => wallOptions(option);

let cached: { key: string; walls: ClipWalls | null } = { key: '', walls: null };

/** The guides at the open station for the options now (null: none open, or no points), worked out once per change. */
export function currentWalls(): ClipWalls | null {
  const station = clipWalls.station;
  if (!station) return null;
  const o = currentOptions();
  const clips = clipsAt(station);
  const key = JSON.stringify([station, o.height, o.thickness, viewsOf(o), clips, cave.version]);
  if (cached.key !== key) {
    let walls: ClipWalls | null = null;
    try {
      walls = viewsOf(o).length ? engine.stationClipWalls(station, o.height, o.thickness, viewsOf(o)) : null;
    } catch {
      walls = null; // the engine is not loaded yet
    }
    cached = { key, walls };
  }
  return cached.walls;
}

/** The guides each panel shows now (the Profile's for the run it shows), and whether picks snap to them. */
export function shownGuides(): { plan: Guide[]; profile: Guide[]; section: Guide[]; snap: boolean } {
  const o = currentOptions();
  const g = guidesFor(currentWalls(), o, cave.run);
  return { ...g, section: cave.station === clipWalls.station ? g.section : [], snap: o.snap }; // the Section shows another station: none there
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
  const lines = wallLinesFrom(shownGuides());
  const made = { map: o.plan ? 0 : null, profile: o.profile ? 0 : null, section: o.section ? 0 : null } as { map: number | null; profile: number | null; section: number | null };
  const errors: string[] = [];
  const count = (r: string, view: 'map' | 'profile' | 'section') => {
    if (r === 'ok') made[view] = (made[view] ?? 0) + 1;
    else errors.push(r);
  };
  engine.editGroup(() => {
    for (const l of lines.map) count(engine.addMapLine('wall', l.points, null, l.closed, true), 'map');
    if (cave.run) for (const l of lines.profile) count(engine.addSketch(cave.run, 'wall', l.points, null, l.closed, true), 'profile');
    if (cave.station === station) for (const l of lines.section) count(engine.addSectionSketch(station, 'wall', l.points, null, l.closed, true), 'section');
  });
  if (errors.length) engine.log('error', 'map', `Some wall lines could not be made: ${errors[0]}`);
  const said = madeLine(made, clipWalls.label);
  clipWalls.message = said;
  engine.log('info', 'map', said);
  changed();
  return said;
}
