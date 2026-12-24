// The tutorial's steps and navigation (lib/tour.ts). Run: npm run test:tour
import { readFileSync } from 'node:fs';
import { drawingSection } from '../src/lib/drawing-section.ts';
import { STEPS, overlapArea, placeClear, progressPct, stepAfter, stepBefore, textOf, visibleSteps } from '../src/lib/tour.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

const free = visibleSteps(false);
const member = visibleSteps(true);
check('free sees 22 steps', free.length === 22);
check('member sees 24 steps', member.length === 24);
check('member-only steps are not in the free list', free.every((s) => !s.member));
check('ids are unique', new Set(STEPS.map((s) => s.id)).size === STEPS.length);
check('starts at the shelf', free[0].id === 'shelf');
const ids = free.map((s) => s.id);
check('shelf steps come before the Map', ids.indexOf('open') < ids.indexOf('welcome'));
check('Pitfall is picked, then opened', ids.indexOf('pick') + 1 === ids.indexOf('open'));
check('the pick step lights the cave list and flashes the Pitfall row', ((s) => s?.target === 'shelf-list' && s.also === 'shelf-sample-pitfall' && s.clickTarget === 'shelf-sample-pitfall')(free.find((x) => x.id === 'pick')));
check('only Pitfall can be picked while picking and opening', ['pick', 'open'].every((i) => free.find((x) => x.id === i)?.lockShelfTo === 'sample:pitfall'));
check('symbols are covered (3 steps: button, panel and arm, place and scale)', ['symbols-button', 'symbols-panel', 'symbols-place'].every((i) => ids.includes(i)));
check('clicking a symbol advances the panel step (not only Next)', free.find((x) => x.id === 'symbols-panel')?.completeWhen === 'symbolArmed');
check('scans are covered (open the panel, add, align under the Map)', ['scans-button', 'scans-add', 'scans-align'].every((i) => ids.includes(i)));
check('no step links a page to a trip by hand (its trips follow its stations)', !ids.includes('scans-link'));
check('scans come after the Notebook and before drawing', ids.indexOf('notebook') < ids.indexOf('scans-button') && ids.indexOf('scans-align') < ids.indexOf('drawtab'));
check('scan steps run in order: add, align', ids.indexOf('scans-add') < ids.indexOf('scans-align'));
check('multi-select is covered (2 steps)', ['select', 'selection-tab'].every((i) => ids.includes(i)));
check('symbols come after drawing and before Profile', ids.indexOf('draw') < ids.indexOf('symbols-button') && ids.indexOf('symbols-place') < ids.indexOf('profile'));
check('the Wall step finishes on release of a stroke', free.find((x) => x.id === 'draw')?.completeWhen === 'mapStroke');
check('the symbol step asks for a drag (place and scale)', free.find((x) => x.id === 'symbols-place')?.completeWhen === 'symbolDragged');
check('the multi-select step also rings the contextual tab when it appears', free.find((x) => x.id === 'select')?.also === 'tab-context');
check('the Selection tab step pulses to draw the eye', free.find((x) => x.id === 'selection-tab')?.pulse === true);
// a pulse says "click this": steps that only point at a button the tutorial does not use stay steady (Nathan, 2026-12-23)
check('Add scans and Align under map do not pulse', ['scans-add', 'scans-align'].every((id) => !free.find((x) => x.id === id)?.pulse));
check('the Selection tab step switches the ribbon to that tab', free.find((x) => x.id === 'selection-tab')?.activate === true);
check('the Selection tab step lights the ribbon body with its tab', (free.find((x) => x.id === 'selection-tab')?.union ?? []).includes('ribbon-body'));
// picking a station opens its Cross Section; in the tutorial's grid (no Cross Section) it must join the Profile's cell, never split the Map
check('a Cross Section opened later joins the Profile as a tab', /section: \{[^}]*openWithin: 'profile'/.test(readFileSync(new URL('../src/lib/workspace.svelte.ts', import.meta.url), 'utf8')));
check('multi-select comes after Profile', ids.indexOf('profile') < ids.indexOf('select'));
check('Rooms is the last member step', member[member.length - 1].id === 'rooms');

// A free visitor is never told about member features.
const banned = /server|rooms?\b|invite|member|account|sync/i;
check('free text never mentions members or the server', free.every((s) => !banned.test(textOf(s, false)) && !banned.test(s.title)));
check('member text differs on the shelf', textOf(STEPS[0], true) !== textOf(STEPS[0], false));

// every step names a target
check('every step has a target', STEPS.every((s) => s.target.length > 0));
// a step is either read-only (Next), a click, or completes itself, never nothing
check('every step can be left', STEPS.every((s) => s.next || s.click || s.completeWhen));

// navigation
check('after step 0 comes 1', stepAfter(free, 0, () => false) === 1);
check('after the last step: null', stepAfter(free, free.length - 1, () => false) === null);
check('skip rule is honoured', stepAfter(free, 0, (s) => s.id === free[1].id) === 2);
check('skipping the last step ends', stepAfter(free, free.length - 2, (s) => s.id === free[free.length - 1].id) === null);
check('back from 3 is 2', stepBefore(free, 3, () => false) === 2);
check('back from 0 stays 0', stepBefore(free, 0, () => false) === 0);
check('back skips skipped steps', stepBefore(free, 3, (s) => s.id === free[2].id) === 1);
check('back never skips below 0', stepBefore(free, 1, (s) => s.id === free[0].id) === 0);

// progress
check('first step is above 0', progressPct(20, 0) === 5);
check('last step is 100', progressPct(20, 19) === 100);
check('empty list is 0', progressPct(0, 0) === 0);

// popup placement: never over the lit box when there is room beside it
{
  const W = 1200, H = 800, pw = 310, ph = 200;
  const box = (p: { x: number; y: number }) => ({ left: p.x, top: p.y, right: p.x + pw, bottom: p.y + ph });
  // the Profile case: a wide panel low on the left, the popup asked for inside it
  const profile = { left: 20, top: 400, right: 700, bottom: 780 };
  const p1 = placeClear({ x: 44, y: 470 }, profile, pw, ph, W, H);
  check('a popup asked for inside the lit box moves out of it', overlapArea(box(p1), profile) === 0);
  check('...to the side with the most room (right here)', p1.x >= profile.right);
  // a clear spot is kept
  const p2 = placeClear({ x: 800, y: 100 }, profile, pw, ph, W, H);
  check('a spot that is already clear is kept', p2.x === 800 && p2.y === 100);
  // a box on the right half: the popup goes left
  const right = { left: 600, top: 100, right: 1180, bottom: 700 };
  const p3 = placeClear({ x: 700, y: 200 }, right, pw, ph, W, H);
  check('a box on the right sends the popup to its left', overlapArea(box(p3), right) === 0 && p3.x + pw <= right.left);
  // the popup always stays in the window
  const p4 = placeClear({ x: -50, y: 9999 }, { left: 0, top: 0, right: 10, bottom: 10 }, pw, ph, W, H);
  check('the popup stays inside the window', p4.x >= 8 && p4.y + ph <= H - 8);
  // nowhere is clear (the box fills the window): it covers as little as it can, never more than where it was asked for
  const full = { left: 0, top: 0, right: W, bottom: H };
  const p5 = placeClear({ x: 400, y: 300 }, full, pw, ph, W, H);
  check('a box that fills the window still gets a popup inside the window', p5.x >= 8 && p5.y >= 8 && p5.x + pw <= W - 8 && p5.y + ph <= H - 8);
}

// After Wall is picked the Map glides in to a stretch of passage (lib/drawing-section.ts)
{
  check('the Wall step still fits the whole cave, so the draw step reads as a move in', free.find((x) => x.id === 'wall')?.fit === true);
  check('the draw step zooms in to a stretch for drawing, not the whole cave', ((s) => s?.zoom === 'drawing' && !s.fit)(free.find((x) => x.id === 'draw')));
  check('symbols are placed at the same close view (it frames the same stretch again)', ((s) => s?.zoom === 'drawing' && !s.fit)(free.find((x) => x.id === 'symbols-place')));
  check('no step between drawing and placing a symbol fits back out', free.slice(ids.indexOf('draw'), ids.indexOf('symbols-place') + 1).every((s) => !s.fit));
  // Nathan (2026-12-23): the Map stays on the same close stretch for selecting, never zooming back out
  check('selecting several things stays on the same close stretch', ((s) => s?.zoom === 'drawing' && !s.fit)(free.find((x) => x.id === 'select')));
  check('no step from drawing to selecting fits back out', free.slice(ids.indexOf('draw'), ids.indexOf('select') + 1).every((s) => !s.fit));
  type P = [number, number, number];
  const leg = (from: P, to: P, style = 'new') => ({ from, to, style });
  // a long level passage A1..A9 along x (10 m legs), a 40 m shaft down at A9 and a short side branch at A2
  const A: P[] = Array.from({ length: 9 }, (_, i) => [i * 10, 0, 0] as P);
  const legs = A.slice(1).map((p, i) => leg(A[i], p));
  legs.push(leg(A[8], [80, 0, -40]), leg(A[1], [10, 3, 0]));
  const scene = {
    stations: [...A, [80, 0, -40] as P, [10, 3, 0] as P].map((at) => ({ at })),
    legs,
    lrud: A.flatMap((p) => [{ from: p, to: [p[0], p[1] + 2, p[2]] as P }, { from: p, to: [p[0], p[1] - 3, p[2]] as P }]),
    bounds: [0, -3, -40, 80, 3, 0],
  };
  const b = drawingSection(scene)!;
  const w = b[3] - b[0];
  check('a stretch of 3 legs (4 stations) is framed, with margin', w > 30 && w < 45);
  check('the stretch is near the middle of the cave', (b[0] + b[3]) / 2 > 25 && (b[0] + b[3]) / 2 < 55);
  check('the stations\' walls (LRUD) are in the box', b[1] < -3 && b[4] > 2);
  check('it does not run through a junction', b[0] >= 10 - 6);
  check('the same scene gives the same stretch', JSON.stringify(drawingSection(scene)) === JSON.stringify(b));
  // a shaft only: never zero size
  const shaft = { stations: [{ at: [0, 0, 0] as P }, { at: [0, 0, -30] as P }], legs: [leg([0, 0, 0], [0, 0, -30])], bounds: [0, 0, -30, 0, 0, 0] };
  const sb = drawingSection(shaft)!;
  check('a cave with no level passage still gets a box of a few metres', sb[3] - sb[0] >= 4 && sb[4] - sb[1] >= 4);
  check('no stations: nothing to frame', drawingSection({ stations: [], legs: [] }) === null);
}

console.log(failures ? `${failures} failed` : 'tour: all passed');
process.exit(failures ? 1 : 0);
