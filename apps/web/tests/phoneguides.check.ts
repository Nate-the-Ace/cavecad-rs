// Wall guides from clips on the phone's sketchpad (spec 2026-12-12-clip-lidar, Decision 7): which station's guides
// show, the options there, and the plan guides as the Map gets them (absolute survey [x east, y north], snapped to in
// the plan frame at the cut height). Run: npm run test:phoneguides
import { PHONE_GUIDES, phoneGuideStation, phoneOptions } from '../src/lib/phone-guides.ts';
import { WALL_DEFAULTS, guideThings, guidesFor, type WallsFromClips } from '../src/lib/clip-walls.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};

const has = (s: string) => s === 'A4' || s === 'B2';
ok(PHONE_GUIDES === 'wallsPhone', 'the switch has its own option id');
ok(phoneGuideStation(true, 'A4', 'B2', has) === 'A4', 'the standing station first');
ok(phoneGuideStation(true, '', 'B2', has) === 'B2', 'no survey session: the picked station');
ok(phoneGuideStation(true, 'A5', 'B2', has) === '', 'standing at a station without clips: none (not the picked one)');
ok(phoneGuideStation(false, 'A4', 'B2', has) === '', 'switch off: none');
ok(phoneGuideStation(true, '', '', has) === '', 'nothing stood at or picked: none');

const desk = { ...WALL_DEFAULTS, profile: true, section: true, plan: false, snap: false, height: 1.6, thickness: 0.5 };
const o = phoneOptions(desk);
ok(o.plan && !o.profile && !o.section && o.snap, 'the phone shows plan guides only and always snaps');
ok(o.height === 1.6 && o.thickness === 0.5, 'the height and slice are the person\'s own');

// the plan guides reach the Map as the engine gives them (absolute survey coordinates), and snap in the plan frame
const w: WallsFromClips = {
  plan: [{ points: [[10, 20], [11, 20.5]], closed: false }, { points: [[3, 3]], closed: false }],
  profile_by_run: [['run', [{ points: [[0, 0], [1, 1]], closed: false }]]],
  section: { points: [[0, 0], [1, 0], [1, 1]], closed: true },
  clips: 1,
  faint: 0,
};
const g = guidesFor(w, o, 'run');
ok(g.plan.length === 1 && g.plan[0].points[0][0] === 10 && g.plan[0].points[0][1] === 20, 'plan guides keep their survey coordinates; a single point is dropped');
ok(g.profile.length === 0 && g.section.length === 0, 'no profile or section guides on the phone');
const frame = { origin: [0, 0, 1.6], u: [1, 0, 0], v: [0, 1, 0] } as unknown as Parameters<typeof guideThings>[1];
const t = guideThings(g.plan, frame);
ok(t.length === 1 && t[0].frame === frame && t[0].geom.type === 'polyline', 'each plan guide is a snap line in the plan frame');

if (bad) {
  console.log(`${bad} failed`);
  process.exit(1);
}
console.log('phone guides: ok');
