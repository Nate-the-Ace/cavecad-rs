// Walls from clips, the pure part: option defaults, views asked for, guides per panel, wall lines made, the result line,
// and guides as snap things. Run: npm run test:clipwalls
import { CLIP_WALLS, CLIP_WALLS_OPTIONS, optionsFor } from '../src/lib/commands.ts';
import { WALL_DEFAULTS, guideThings, shiftGuides, guidesFor, madeLine, viewsOf, wallLinesFrom, wallOptions, type WallsFromClips } from '../src/lib/clip-walls.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};

// defaults (spec Decision 2): all views on, 1.0 m up, 0.3 m thick, snap on
ok(optionsFor(CLIP_WALLS) === CLIP_WALLS_OPTIONS, 'the command has its own options');
ok(CLIP_WALLS_OPTIONS.every((o) => o.id && o.label && o.hint), 'every option is described');
ok(JSON.stringify(WALL_DEFAULTS) === JSON.stringify({ plan: true, profile: true, section: true, height: 1, thickness: 0.3, snap: true }), 'defaults');
const none = <T>(_: string, f: T) => f;
ok(JSON.stringify(wallOptions(none)) === JSON.stringify(WALL_DEFAULTS), 'nothing set reads the defaults');
const set: Record<string, number | boolean> = { wallsProfile: false, wallsHeight: 1.6, wallsSlice: 0 };
const o = wallOptions(<T>(id: string, f: T) => (id in set ? (set[id] as T) : f));
ok(o.height === 1.6 && !o.profile && o.thickness === 0.3, 'set values are read; a slice of nothing falls back to the default');
ok(viewsOf(WALL_DEFAULTS).join() === 'plan,profile,section' && viewsOf(o).join() === 'plan,section', 'views asked for follow the toggles');

// guides per panel
const w: WallsFromClips = {
  plan: [
    { points: [[0, 0], [1, 0], [2, 0.1]], closed: false },
    { points: [[0, 2]], closed: false }, // one point: no line
    { points: [[5, 5], [6, 5], [6, 6]], closed: true },
  ],
  profile_by_run: [
    ['run-a', [{ points: [[0, 1], [1, 1.2]], closed: false }, { points: [[0, -1], [1, -1.1]], closed: false }]],
    ['run-b', [{ points: [[9, 1], [10, 1]], closed: false }]],
  ],
  section: { points: [[-1, 0], [0, 1], [1, 0], [0, -1]], closed: true },
  clips: 2,
  faint: 1,
};
const g = guidesFor(w, WALL_DEFAULTS, 'run-a');
ok(g.plan.length === 2 && g.profile.length === 2 && g.section.length === 1, 'every view gets its drawable guides');
ok(guidesFor(w, WALL_DEFAULTS, 'run-b').profile[0].points[0][0] === 9, 'the Profile shows the guides of the run it shows');
ok(guidesFor(w, WALL_DEFAULTS, 'nope').profile.length === 0, 'a run without the station shows none');
ok(guidesFor(w, o, 'run-a').profile.length === 0, 'a view switched off shows none');
ok(guidesFor(null, WALL_DEFAULTS, 'run-a').plan.length === 0, 'no clips, no guides');
ok(guidesFor({ ...w, section: { points: [[0, 0], [1, 1]], closed: true } }, WALL_DEFAULTS, '').section.length === 0, 'a closed guide needs three points');

// wall lines: one per guide, closed stays closed, points copied (the guides are never changed)
const made = wallLinesFrom(g);
ok(made.map.length === 2 && made.profile.length === 2 && made.section.length === 1, 'one wall line per guide');
ok(made.map[1].closed && made.section[0].closed && !made.map[0].closed, 'closed guides make closed lines');
made.map[0].points[0][0] = 99;
ok(w.plan[0].points[0][0] === 0, 'the guides are not changed by the lines made from them');

// result line
ok(madeLine({ map: 2, profile: 2, section: 1 }, 'A4') === 'Made 2 wall lines on the Map, 2 in Profile and 1 in Cross Section from the clips at A4.', 'result line');
ok(madeLine({ map: null, profile: 1, section: 3 }, 'A4') === 'Made 1 wall line in Profile and 3 in Cross Section from the clips at A4.', 'views off are not named');
ok(madeLine({ map: 1, profile: null, section: null }, 'A4') === 'Made 1 wall line on the Map from the clips at A4.', 'one view');
ok(madeLine({ map: 0, profile: 0, section: 0 }, 'A4').startsWith('No wall guides'), 'nothing to make says so');
ok(madeLine({ map: null, profile: null, section: null }, 'A4').startsWith('No view is on'), 'no view on says so');

// snap things
const frame = { origin: [0, 0, 3] as [number, number, number], u: [1, 0, 0] as [number, number, number], v: [0, 1, 0] as [number, number, number] };
const things = guideThings(g.plan, frame);
ok(things.length === 2 && things.every((t) => t.kind === 'line' && t.geom.type === 'polyline' && t.frame === frame), 'guides snap as polylines in their plane');
ok(things[1].geom.type === 'polyline' && things[1].geom.closed === true && new Set(things.map((t) => t.id)).size === 2, 'closed kept, ids unique');

// a station drawn unadjusted: its guides move with it
const moved = shiftGuides(g.profile, [0.5, -0.25]);
ok(moved[0].points[0][0] === 0.5 && moved[0].points[0][1] === 0.75 && g.profile[0].points[0][0] === 0, 'guides move with their station, the cut ones unchanged');
ok(shiftGuides(g.profile, [0, 0]) === g.profile, 'no move gives the same guides');

console.log(bad ? 'FAILED' : 'clip walls checks ok');
process.exit(bad ? 1 : 0);
