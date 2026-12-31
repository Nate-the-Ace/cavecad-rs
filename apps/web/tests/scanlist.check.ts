// The Scans panel's list (lib/scan-list.ts). Run: node --experimental-strip-types tests/scanlist.check.ts
import assert from 'node:assert/strict';
import { fileOrder, listRows, nextUnfinished } from '../src/lib/scan-list.ts';

const trips = [{ id: 't1', name: 'Entrance' }, { id: 't2', name: 'Lower Maze' }, { id: 't3', name: 'Sump' }];
const base = {
  pages: ['Fall/Page 1.png', 'Spring/Page 1.jpg', 'Summer/Page 2.jpg'],
  trips,
  of: [
    { path: 'Spring/Page 1.jpg', trips: ['t1'], home: 't1' },
    { path: 'Summer/Page 2.jpg', trips: ['t2', 't3'], home: 't2' },
  ],
  done: new Set(['Spring/Page 1.jpg']),
  shut: new Set<string>(),
  find: '',
  hideDone: false,
  on: '',
};
const files = (o = {}) => fileOrder(listRows({ ...base, ...o }));
assert.deepEqual(files(), ['Spring/Page 1.jpg', 'Summer/Page 2.jpg', 'Fall/Page 1.png'], 'trips, then folders; each page once');
const heads = listRows(base).filter((r) => r.kind !== 'file').map((r) => [r.kind, r.name, r.done, r.count]);
assert.deepEqual(heads, [['trip', 'Entrance', 1, 1], ['trip', 'Lower Maze', 0, 1], ['folder', 'Fall', 0, 1]]);
assert.deepEqual(files({ find: 'sump' }), ['Summer/Page 2.jpg'], 'found by its other trip');
assert.deepEqual(files({ find: 'page 1' }), ['Spring/Page 1.jpg', 'Fall/Page 1.png']);
assert.deepEqual(files({ find: 'spring' }), ['Spring/Page 1.jpg'], 'found by its folder');
assert.deepEqual(files({ hideDone: true }), ['Summer/Page 2.jpg', 'Fall/Page 1.png']);
assert.equal(files({ hideDone: true, on: 'Spring/Page 1.jpg' }).length, 3, 'the page on show stays');
assert.deepEqual(files({ shut: new Set(['trip:t1']) }), ['Summer/Page 2.jpg', 'Fall/Page 1.png']);
assert.equal(files({ shut: new Set(['trip:t1']), find: 'page' }).length, 3, 'a search opens everything');
// a trip that is gone, or a page on no trip: back in its folder
assert.ok(listRows({ ...base, of: [{ path: 'Spring/Page 1.jpg', trips: [], home: null }] }).some((r) => r.kind === 'folder' && r.name === 'Spring'));
const order = ['a', 'b', 'c'];
assert.equal(nextUnfinished(order, new Set(['b']), 'a'), 'c');
assert.equal(nextUnfinished(order, new Set(['c']), 'c'), 'a', 'round to the start');
assert.equal(nextUnfinished(order, new Set(order), 'a'), '', 'all complete: stay');
console.log('scan list: ok');
