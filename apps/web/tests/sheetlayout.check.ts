// Page layout on sheets (sheet-layout.ts): the legend's entries in rows and columns, the colour of styled words in
// colour and in black and white, what each viewframe shows, and the main frame's extent outlined on an inset.
import { LEGEND_HEAD, frameKind, insetOutline, legendSlots, mainFrame, paperToFrameMap, profileRun, styledColour } from '../src/lib/sheet-layout.ts';
import { frameTransform } from '../src/lib/sheet-geom.ts';
import type { PlacedFrame } from '../src/lib/engine';

let failed = 0;
const ok = (cond: boolean, what: string) => {
  if (!cond) {
    failed++;
    console.error(`FAIL ${what}`);
  }
};
const near = (a: number, b: number, what: string, eps = 1e-9) => ok(Math.abs(a - b) < eps, `${what}: ${a} != ${b}`);

// the legend: a 2.6 x (0.3 + 3 x 0.26 + 0.08) inch box at (1, 1), two columns of three rows
const rect: [number, number, number, number] = [1, 1, 3.6, 1 + 0.3 + 3 * 0.26 + 0.08];
const slots = legendSlots(rect, 2, 3, 5);
ok(slots.length === 5, 'five entries, five slots');
near(slots[0].x, 1, 'first entry: left column');
near(slots[1].x, 2.3, 'second entry: right column (filled a row at a time)');
near(slots[2].x, 1, 'third entry: back to the left column');
near(slots[0].w, 1.3, 'two columns share the width');
near(slots[0].y, slots[1].y, 'a row shares its middle');
near(slots[0].y, rect[3] - LEGEND_HEAD - 0.13, 'the first row sits half a row below the caption');
near(slots[0].y - slots[2].y, 0.26, 'rows are a row apart');
ok(slots.every((s) => s.y > rect[1] && s.y < rect[3] - LEGEND_HEAD), 'every entry inside the box, below the caption');
ok(legendSlots(rect, 2, 3, 20).length === 6, 'never more entries than the box has slots');
ok(legendSlots([0, 0, 2.6, 2.3], 2, 6, 20).length === 12, 'at most 12 entries');
ok(legendSlots(rect, 2, 3, 0).length === 0, 'no entries, no slots');
ok(legendSlots(rect, 0, 0, 3).length === 1, 'columns and rows held to at least one');

// styled words
ok(styledColour(true, false, '#f3e9d2', '#111111') === '#ffffff', 'B&W: paper text is white');
ok(styledColour(false, false, '#f3e9d2', '#111111') === '#000000', 'B&W: ink text is black');
ok(styledColour(true, true, '#f3e9d2', '#111111') === '#f3e9d2', 'colour: paper text in the paper colour');
ok(styledColour(false, true, '#f3e9d2', '#222222') === '#222222', 'colour: ink text in the ink');

// what a frame shows
ok(frameKind('') === 'plan', 'empty shows: the map');
ok(frameKind('section:a1') === 'section', 'section');
ok(frameKind('profile:main') === 'profile', 'profile');
ok(frameKind('profile') === 'other', 'a bare profile is no profile frame (cave-sheet wants profile:<run>)');
ok(frameKind('inset') === 'inset', 'inset');
ok(frameKind('elevation:n') === 'other' && frameKind('insets') === 'other', 'a kind a newer version wrote: other, drawn as nothing');
ok(profileRun('profile:r-2') === 'r-2' && profileRun('profile') === '', 'the profile frame\'s run');
const pf = (o: Partial<PlacedFrame>): PlacedFrame => ({ id: 'f', rect: [0, 0, 1, 1], clip: [], center: [0, 0], k: 1, twist: 0, hidden: [], label: '', shows: '', ...o });
ok(mainFrame([pf({ id: 'i', shows: 'inset' }), pf({ id: 'm' }), pf({ id: 'd' })])?.id === 'm', 'the main frame is the first plan frame');
ok(mainFrame([pf({ id: 'p', shows: 'profile:x' })])?.id === 'p', 'no plan frame: the first frame');
ok(mainFrame([]) === null, 'no frames: none');

// paper to map and back through a turned frame
const turned = pf({ rect: [2, 1, 6, 4], center: [100, 50], k: 0.05, twist: 30 });
for (const p of [[2, 1], [6, 4], [3.3, 2.2]] as [number, number][]) {
  const m = paperToFrameMap(turned, p);
  const back = frameTransform(turned)(m[0], m[1]);
  near(back[0], p[0], `round trip x ${p}`, 1e-9);
  near(back[1], p[1], `round trip y ${p}`, 1e-9);
}

// the inset outline: a main frame 4 x 3 in at 1 in = 10 m (k 0.1) centred on (100, 50); an inset at k 0.01 on the same
// centre shows that 40 x 30 m box as 0.4 x 0.3 in around its own middle
const main = pf({ id: 'm', rect: [1, 1, 5, 4], center: [100, 50], k: 0.1 });
const inset = pf({ id: 'i', rect: [6, 5, 8, 6.5], center: [100, 50], k: 0.01, shows: 'inset' });
const o = insetOutline(main, inset);
ok(o.length === 4, 'four corners');
near(o[0][0], 7 - 0.2, 'lower left x');
near(o[0][1], 5.75 - 0.15, 'lower left y');
near(o[2][0], 7 + 0.2, 'upper right x');
near(o[2][1], 5.75 + 0.15, 'upper right y');
// the main frame moved 10 m east: the outline follows
const moved = insetOutline({ ...main, center: [110, 50] }, inset);
near(moved[0][0] - o[0][0], 0.1, 'the outline follows the main frame');
// a turned main frame: its outline is turned the other way on an unturned inset, same size
const mt = insetOutline({ ...main, twist: 90 }, inset);
near(Math.hypot(mt[1][0] - mt[0][0], mt[1][1] - mt[0][1]), 0.4, 'turned: the bottom edge keeps its length');
near(mt[1][0] - mt[0][0], 0, 'turned 90: the bottom edge runs up and down on the inset', 1e-9);

if (failed) {
  console.error(`${failed} sheet layout check(s) failed`);
  process.exit(1);
}
console.log('sheet layout: all checks passed');
