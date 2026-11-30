// The tutorial's steps and navigation (lib/tour.ts). Run: npm run test:tour
import { STEPS, progressPct, stepAfter, stepBefore, textOf, visibleSteps } from '../src/lib/tour.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

const free = visibleSteps(false);
const member = visibleSteps(true);
check('free sees 18 steps', free.length === 18);
check('member sees 20 steps', member.length === 20);
check('member-only steps are not in the free list', free.every((s) => !s.member));
check('ids are unique', new Set(STEPS.map((s) => s.id)).size === STEPS.length);
check('starts at the shelf', free[0].id === 'shelf');
const ids = free.map((s) => s.id);
check('shelf steps come before the Map', ids.indexOf('open') < ids.indexOf('welcome'));
check('symbols are covered (3 steps: button, panel and arm, place and scale)', ['symbols-button', 'symbols-panel', 'symbols-place'].every((i) => ids.includes(i)));
check('clicking a symbol advances the panel step (not only Next)', free.find((x) => x.id === 'symbols-panel')?.completeWhen === 'symbolArmed');
check('multi-select is covered (2 steps)', ['select', 'selection-tab'].every((i) => ids.includes(i)));
check('symbols come after drawing and before Profile', ids.indexOf('draw') < ids.indexOf('symbols-button') && ids.indexOf('symbols-place') < ids.indexOf('profile'));
check('the Wall step finishes on release of a stroke', free.find((x) => x.id === 'draw')?.completeWhen === 'mapStroke');
check('the symbol step asks for a drag (place and scale)', free.find((x) => x.id === 'symbols-place')?.completeWhen === 'symbolDragged');
check('the multi-select step also rings the contextual tab when it appears', free.find((x) => x.id === 'select')?.also === 'tab-context');
check('the Selection tab step pulses to draw the eye', free.find((x) => x.id === 'selection-tab')?.pulse === true);
check('the Selection tab step switches the ribbon to that tab', free.find((x) => x.id === 'selection-tab')?.activate === true);
check('the Selection tab step lights the ribbon body with its tab', (free.find((x) => x.id === 'selection-tab')?.union ?? []).includes('ribbon-body'));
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

console.log(failures ? `${failures} failed` : 'tour: all passed');
process.exit(failures ? 1 : 0);
