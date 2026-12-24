// Previous shot's stepping (lib/shot-review.ts): back from live is the newest shot, forward from the newest is live,
// every shot is visited once in order, and nothing is skipped or removed.
// Run: npm run test:shotreview
import { changedShots, reviewBanner, reviewStep } from '../src/lib/shot-review.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

const all = ['s1', 's2', 's3', 's4'];
check('back from live is the newest', reviewStep(all, '', -1) === 's4');
check('forward from live stays live', reviewStep(all, '', 1) === '');
check('back one', reviewStep(all, 's3', -1) === 's2');
check('back from the first stays there', reviewStep(all, 's1', -1) === 's1');
check('forward from the newest is live', reviewStep(all, 's4', 1) === '');
check('a shot gone from the trip starts again at the newest', reviewStep(all, 'gone', -1) === 's4');
check('no shots, nothing to look at', reviewStep([], '', -1) === '');
// stepping back then forward visits every shot once, in order
const back: string[] = [];
let at = '';
for (let i = 0; i < all.length; i++) back.push((at = reviewStep(all, at, -1)));
check('back visits every shot newest first', back.join() === 's4,s3,s2,s1');
const fwd: string[] = [];
while ((at = reviewStep(all, at, 1))) fwd.push(at);
check('forward visits the rest in order then live', fwd.join() === 's2,s3,s4');
check('banner counts', reviewBanner(all, 's2', 4).text === 'Shot 2 of 4');
check('new shots since looking back', reviewBanner([...all, 's5', 's6'], 's2', 4).fresh === 2);

// flags: which shots another phone's ops change
const ops = JSON.stringify([
  { action: { Create: { id: 'new', kind: 'Shot' } } },
  { action: { Set: { id: 'new', field: 'ShotTo', value: { Ref: 'x' } } } },
  { action: { Set: { id: 's2', field: 'ShotTo', value: { Ref: 'y' } } } },
  { action: { Set: { id: 's2', field: 'ShotNote', value: { Text: 'n' } } } },
  { action: { Set: { id: 's3', field: 'ShotDistance', value: { Number: 4 } } } },
  { action: { Set: { id: 's1', field: 'ShotSplay', value: { Flag: true } } } },
]);
check('changed shots: existing ones, flagged fields, each once', changedShots(ops, (id) => id !== 'new').join() === 's2,s1');
check('garbage is no change', changedShots('nope', () => true).length === 0);

if (failures) {
  console.log(`${failures} failed`);
  process.exit(1);
}
console.log('all passed');
