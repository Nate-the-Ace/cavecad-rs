// The cave's picture growing into the drawing (src/lib/flight-math.ts): both ends land where they should.
import { after, fitted, placeOf, put, sizeOf, undone, type Pt2 } from '../src/lib/flight-math.ts';

let failed = 0;
const near = (got: number[], want: number[], what: string) => {
  const ok = got.every((g, i) => Math.abs(g - want[i]) < 1e-6);
  if (!ok) failed++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${ok ? '' : `: ${got} not ${want}`}`);
};

const large = placeOf([0, 0], [10, 0], [100, 200], [100, 250])!; // five times as big, a quarter turn
near(put(large, [0, 0]), [100, 200], 'the first point lands');
near(put(large, [10, 0]), [100, 250], 'the second point lands');
near([sizeOf(large)], [5], 'its size');
near(put(undone(large), put(large, [3, 7])), [3, 7], 'undone takes it back');
const small = fitted([-5, -5, 20, 10], { left: 0, top: 200, width: 60, height: 60 });
near(put(small, [5, 0]), [30, 230], 'a picture sits in the middle of its box');
near([sizeOf(small)], [3], 'and is shown whole');
const p: Pt2 = [4, 2];
near(put(after(small, undone(large)), put(large, p)), put(small, p), 'the large drawing shrinks onto the small one');
near([placeOf([1, 1], [1, 1], [0, 0], [5, 5]) === null ? 1 : 0], [1], 'one point alone places nothing');
if (failed) throw new Error(`${failed} failed`);
console.log('flight: all passed');
