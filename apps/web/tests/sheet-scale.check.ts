// A typed plot scale (spec 2026-12-14-sheets-frames-registry decision 13): paper to ground as 1:N or N, or an inch on
// paper to so many feet or metres of cave; anything else, or a scale outside 1:10 to 1:100 000, is refused.
import { parseScale } from '../src/lib/sheet-scale.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
const near = (a: number | null, b: number) => a !== null && Math.abs(a - b) < 1e-9;

ok(near(parseScale('1:240'), 20), '1:240 is 20 ft per inch');
ok(near(parseScale('240'), 20), 'a bare N is 1:N');
ok(near(parseScale(' 1 : 1000 '), 1000 / 12), 'spaces are fine');
ok(near(parseScale('1" = 20 ft'), 20), '1" = 20 ft');
ok(near(parseScale('1 in = 20 ft'), 20), '1 in = 20 ft');
ok(near(parseScale('1 inch = 20 feet'), 20), 'words spelled out');
ok(near(parseScale('1 in = 6 m'), 6 / 0.3048), 'metres of cave per inch');
ok(near(parseScale('1:1,200'), 100) && near(parseScale('1,200'), 100), 'thousands separators');
ok(near(parseScale('1:24,000'), 2000) && near(parseScale('1 in = 1,000 ft'), 1000), 'more thousands separators');
ok(parseScale('1:1,20') === null && parseScale('1:,200') === null, 'a misplaced comma is refused');
ok(parseScale('') === null && parseScale('abc') === null && parseScale('2:100') === null, 'junk is refused');
ok(parseScale('1:5') === null && parseScale('1:200000') === null && parseScale('1:-5') === null, 'out of range is refused');

if (bad) process.exit(1);
console.log('sheet scale ok');
