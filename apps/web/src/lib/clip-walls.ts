// Walls from clips, the pure part (spec 2026-12-12-clip-lidar, Decisions 2-6): the options with their defaults, which
// views to ask the engine for, which guides each panel shows, the wall lines "Make wall lines" makes from them, the
// result line, and the guides as things object snap can land on. Browser-free: checked in tests/clipwalls.check.ts.

import { CLIP_WALLS_OPTIONS, type OptionDef } from './commands.ts';
import type { SnapFrame, SnapThing } from './snap-types.ts';

/** A wall guide (as the engine gives it): vertices in the view's own coordinates; `closed` joins the last to the first. */
export interface Guide {
  points: [number, number][];
  closed: boolean;
}

/** What the engine's `station_clip_walls` gives (only the parts used here). */
export interface WallsFromClips {
  plan: Guide[];
  profile_by_run: [string, Guide[]][];
  section: Guide | null;
  clips: number;
  faint: number;
}

/** The settings of Walls from clips, lengths in metres. */
export interface WallOptions {
  plan: boolean;
  profile: boolean;
  section: boolean;
  height: number;
  thickness: number;
  snap: boolean;
}

const def = (id: string): OptionDef => CLIP_WALLS_OPTIONS.find((d) => d.id === id)!;
const dflt = <T>(id: string): T => (def(id) as unknown as { default: T }).default;

/** The defaults, from the option defs in commands.ts (one source): all views on, 1.0 m up, 0.3 m thick, snap on. */
export const WALL_DEFAULTS: WallOptions = {
  plan: dflt('wallsPlan'),
  profile: dflt('wallsProfile'),
  section: dflt('wallsSection'),
  height: dflt('wallsHeight'),
  thickness: dflt('wallsSlice'),
  snap: dflt('wallsSnap'),
};

/** The options as they stand, read through `get` (the app's `option(id, default)`). */
export function wallOptions(get: <T extends number | boolean>(id: string, fallback: T) => T): WallOptions {
  const thickness = get('wallsSlice', WALL_DEFAULTS.thickness);
  return {
    plan: get('wallsPlan', WALL_DEFAULTS.plan),
    profile: get('wallsProfile', WALL_DEFAULTS.profile),
    section: get('wallsSection', WALL_DEFAULTS.section),
    height: get('wallsHeight', WALL_DEFAULTS.height),
    thickness: thickness > 0 ? thickness : WALL_DEFAULTS.thickness,
    snap: get('wallsSnap', WALL_DEFAULTS.snap),
  };
}

/** The views to ask the engine for. */
export function viewsOf(o: WallOptions): ('plan' | 'profile' | 'section')[] {
  return [...(o.plan ? ['plan' as const] : []), ...(o.profile ? ['profile' as const] : []), ...(o.section ? ['section' as const] : [])];
}

/** A guide that can be a line: two points at least, three for a closed one. */
const drawable = (g: Guide): boolean => g.points.length >= (g.closed ? 3 : 2);

/** The guides each panel shows: plan (survey [x, y]), the Profile run `run` ([s, z]), the Section ([across, up]). */
export function guidesFor(w: WallsFromClips | null, o: WallOptions, run: string): { plan: Guide[]; profile: Guide[]; section: Guide[] } {
  if (!w) return { plan: [], profile: [], section: [] };
  return {
    plan: o.plan ? w.plan.filter(drawable) : [],
    profile: o.profile ? (w.profile_by_run.find(([k]) => k === run)?.[1] ?? []).filter(drawable) : [],
    section: o.section && w.section && drawable(w.section) ? [w.section] : [],
  };
}

/** One wall line to make: the guide's points as they are (a closed guide makes a closed line). */
export interface WallLine {
  points: [number, number][];
  closed: boolean;
}

/** The wall lines "Make wall lines" makes in each panel from the guides shown. */
export function wallLinesFrom(g: { plan: Guide[]; profile: Guide[]; section: Guide[] }): { map: WallLine[]; profile: WallLine[]; section: WallLine[] } {
  const line = (x: Guide): WallLine => ({ points: x.points.map((p) => [p[0], p[1]] as [number, number]), closed: x.closed });
  return { map: g.plan.map(line), profile: g.profile.map(line), section: g.section.map(line) };
}

const lines = (n: number) => `${n} wall line${n === 1 ? '' : 's'}`;

/** The result line: "Made 2 wall lines on the Map, 2 in Profile and 1 in Cross Section from the clips at A4." Only the
 *  views that were on are named. */
export function madeLine(made: { map: number | null; profile: number | null; section: number | null }, station: string): string {
  const parts: string[] = [];
  if (made.map !== null) parts.push(`${lines(made.map)} on the Map`);
  if (made.profile !== null) parts.push(`${parts.length ? made.profile : lines(made.profile)} in Profile`);
  if (made.section !== null) parts.push(`${parts.length ? made.section : lines(made.section)} in Cross Section`);
  if (!parts.length) return `No view is on: turn on Plan, Profile or Section to make wall lines from the clips at ${station}.`;
  const total = (made.map ?? 0) + (made.profile ?? 0) + (made.section ?? 0);
  if (total === 0) return `No wall guides at this cut from the clips at ${station}: try another height or a thicker slice.`;
  const said = parts.length === 1 ? parts[0] : `${parts.slice(0, -1).join(', ')} and ${parts[parts.length - 1]}`;
  return `Made ${said} from the clips at ${station}.`;
}

/** The guides as things object snap lands on (nearest, endpoint, midpoint, ... of each polyline) in `frame`. */
export function guideThings(guides: Guide[], frame: SnapFrame, prefix = 'guide'): SnapThing[] {
  return guides.filter(drawable).map((g, i) => ({ id: `${prefix}:${i}`, kind: 'line' as const, frame, geom: { type: 'polyline' as const, pts: g.points.map((p) => [p[0], p[1]] as [number, number]), closed: g.closed }, label: 'wall guide' }));
}

/** The phone's switch "Wall guides from clips" (Settings > Sketch; spec Decision 7): an option id, on by default. */
export const PHONE_GUIDES = 'wallsPhone';

/** The station whose guides the phone's sketchpad shows: the standing station of the survey session, else the one
 *  picked, when the switch is on and that station has clips with depth; '' for none. */
export function phoneGuideStation(on: boolean, standing: string, picked: string, hasClips: (station: string) => boolean): string {
  if (!on) return '';
  const st = standing || picked;
  return st && hasClips(st) ? st : '';
}

/** The options on the phone (no ribbon there): plan guides only, always snapped to, at the person's height and slice. */
export const phoneOptions = (o: WallOptions): WallOptions => ({ ...o, plan: true, profile: false, section: false, snap: true });

/** The guide colour (the approved mockup's), used by every view. */
export const GUIDE_CSS = '#d9480f';

/** Draws guides dashed in the guide colour on a flat pane, through its `toScreen`. */
export function drawGuides(g: CanvasRenderingContext2D, guides: Guide[], toScreen: (u: number, v: number) => [number, number]) {
  if (!guides.length) return;
  g.save();
  g.strokeStyle = GUIDE_CSS;
  g.lineWidth = 2;
  g.lineJoin = 'round';
  g.setLineDash([7, 4]);
  for (const l of guides) {
    g.beginPath();
    l.points.forEach(([u, v], i) => {
      const [x, y] = toScreen(u, v);
      if (i) g.lineTo(x, y);
      else g.moveTo(x, y);
    });
    if (l.closed) g.closePath();
    g.stroke();
  }
  g.restore();
}

/** Guides moved by `d` (a station drawn elsewhere than where they were cut, as in an unadjusted Profile); the same
 *  guides when `d` is no move. */
export function shiftGuides(guides: Guide[], d: [number, number]): Guide[] {
  if (d[0] === 0 && d[1] === 0) return guides;
  return guides.map((l) => ({ closed: l.closed, points: l.points.map(([u, v]) => [u + d[0], v + d[1]] as [number, number]) }));
}
