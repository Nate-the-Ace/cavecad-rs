// Run: npm run test:shelfview
import assert from 'node:assert/strict';
import { drawable, drawCave, factsOf, nextColumns, ordered, readShelfView } from '../src/lib/shelf-view.ts';

const trip = (lines: number[][], ends: string[] = []) => ({ lines, ends }) as never;
const cave = (o: object) => ({ empty: false, length_m: 10, depth_m: null, stations: 2, worst_percent: null, trips: [], ends: [], ...o }) as never;

assert.deepEqual(readShelfView(null), { view: 'pictures', sort: 'saved', columns: 0 });
assert.deepEqual(readShelfView('{"view":"list","sort":"nonsense"}'), { view: 'list', sort: 'saved', columns: 0 });
assert.deepEqual(readShelfView('not json'), { view: 'pictures', sort: 'saved', columns: 0 });
assert.equal(readShelfView('{"columns":4}').columns, 4);
assert.equal(readShelfView('{"columns":99}').columns, 0);
assert.deepEqual([1, 2, 3, 4].map((n) => nextColumns(n, 670)), [2, 3, 4, 2], 'an upright iPad: two to four across');

const c = (name: string, when: number, length_m: number, star = false) => ({ name, when, star, summary: cave({ length_m }) });
const list = [c('B 10', 1, 5), c('B 2', 3, 9), c('A', 2, 7, true)];
const names = (sort: 'saved' | 'name' | 'length') => ordered(list, sort).map((x) => x.name).join();
assert.equal(names('saved'), 'A,B 2,B 10', 'a favourite is first in any order');
assert.equal(names('name'), 'A,B 2,B 10');
assert.equal(names('length'), 'A,B 2,B 10');

assert.deepEqual(factsOf(cave({ empty: true }), String), []);
assert.deepEqual(factsOf(cave({ depth_m: 3, worst_percent: 1.25 }), (m) => `${m} m`, '5 m³').map((f) => f.join(' ')), ['Surveyed 10 m', 'Stations 2', 'Trips 0', 'Depth 3 m', 'Worst loop 1.3% off', 'Void 5 m³']);

// a flat cave from above (north up, so y is turned over), one trip apart from the rest
const flat = cave({ trips: [trip([[0, 0, 0, 100, 50, 5]]), trip([[100, 50, 5, 200, 0, 0]], ['Z'])], ends: [{ station: 'Z', trip: 1, at: [200, 0, 0] }, { station: 'Q', trip: 0, at: null }] });
const seen = drawCave(flat, 1, 100, 50)!;
assert.equal(seen.rest, 'M0 0L100 -50');
assert.equal(seen.lit, 'M100 -50L200 0');
assert.deepEqual(seen.ends, [[200, -0]]);
assert.equal(drawCave(flat, null, 100, 50)!.box, seen.box, 'the cave stays where it is, whichever trip is lit');

// a pit from the side, along the way it is wider
const pit = drawCave(cave({ trips: [trip([[0, 0, 300, 5, 20, 0]])] }), null, 100, 100)!;
assert.equal(pit.rest, 'M0 -300L20 0');

assert.equal(drawable(cave({ trips: [{ ends: [] }] })), false, 'a summary from before the pictures');
assert.equal(drawCave(cave({}), null, 10, 10), null);
console.log('shelf view: ok');
