// The sketches' words, lists and bend (lib/place-words.ts, lib/sketch-props.ts, lib/scan-warp.ts).
// Run: node --experimental-strip-types tests/place.check.ts
import assert from 'node:assert/strict';
import { area, bump, inOrder, nextName, offers, quarter, sketchTitle, slideWall, snapWall, stateWords, waitingFor } from '../src/lib/place-words.ts';
import { sketchProps } from '../src/lib/sketch-props.ts';
import { placedRef, parseScanRef, scanRefId, SKETCH } from '../src/lib/scan-ref.ts';
import { warpAt } from '../src/lib/scan-warp.ts';

const pin = (label: string, known = true) => ({ x: 0, y: 0, label, station: known ? label : '', known });
const sk = (id: string, kind: string | null, names: string[], more = {}) => ({ id, kind, names: names.map((n) => pin(n)), state: { state: 'placed' }, ready: true, done: false, turn: 0, ...more }) as any;

// titles and order: plans, profiles, sections, each by station, counting A10 after A9
assert.equal(sketchTitle(sk('1', 'plan', ['A10', 'A2', 'A9'])), 'Plan A2 to A10');
assert.equal(sketchTitle(sk('1', 'section', ['A4'])), 'Section A4');
assert.equal(sketchTitle(sk('1', null, [])), 'New sketch');
assert.deepEqual(inOrder([sk('a', 'section', ['A10']), sk('b', null, []), sk('c', 'section', ['A9']), sk('d', 'profile', ['B1']), sk('e', 'plan', ['C1'])]).map((k) => k.id), ['e', 'd', 'c', 'a', 'b']);

// the next name goes on from the last, fills gaps, and stops when every surveyed one is placed
assert.equal(bump('A9'), 'A10');
assert.equal(bump('A09'), 'A10');
assert.equal(bump('ENT'), '');
const A = ['A1', 'A2', 'A3', 'A4'];
assert.equal(nextName([], A), '');
assert.equal(nextName(['A1', 'A2'], A), 'A3');
assert.equal(nextName(['A1', 'A4'], A), 'A2', 'the run ends at A4: back to the gap');
assert.equal(nextName(A, A), '');
assert.equal(nextName(['B1', 'B2'], A), 'B3', 'not surveyed yet: straight on');

// what the name box offers
const base = { typed: 'A3', guess: true, kind: 'plan' as const, at: [10, 0] as [number, number], near: [['A4', 90, 0], ['A2', 20, 0], ['A3', 11, 0]] as [string, number, number][], surveyed: A, on: ['A1'], sections: ['A2'] };
assert.deepEqual(offers(base).map((o) => o.name), ['A3', 'A2', 'A4'], 'the guess, then the nearest');
assert.deepEqual(offers({ ...base, typed: 'a1', guess: false }), [{ name: 'A1', note: 'moves it here' }]);
assert.deepEqual(offers({ ...base, typed: 'B7', guess: false }), [{ name: 'B7', note: 'not surveyed yet' }]);
assert.deepEqual(offers({ ...base, typed: '', kind: 'section' }), [], 'a section is never guessed at');
assert.deepEqual(offers({ ...base, typed: 'A', guess: false, kind: 'section' }).map((o) => o.name), ['A'], 'nor completed');
assert.equal(offers({ ...base, typed: 'A2', guess: false, kind: 'section' })[0].note, 'has a section');

assert.equal(stateWords({ state: 'needs', of: 'stations' }, sk('1', 'plan', ['A1'])).text, '1 of 2 stations');
assert.deepEqual(stateWords({ state: 'waiting', of: ['B1'] }, sk('1', 'plan', [])), { tone: 'wait', text: 'Waiting for B1' });
const late = { ...sk('1', 'plan', []), names: [pin('B2', false), pin('A1')] };
assert.deepEqual(waitingFor([late, { ...late, id: '2', names: [pin('b2 ', false)] }]), [{ name: 'B2', ids: ['1', '2'] }]);

assert.deepEqual(snapWall({ x: 10, y: 10 }, 2, 12), { x: 2, y: 10, side: 'left' });
assert.deepEqual(snapWall({ x: 10, y: 10 }, 12, 30), { x: 10, y: 30, side: 'down' });
// on a page looked at turned a quarter clockwise, what is down the page is to the left
assert.deepEqual(snapWall({ x: 10, y: 10 }, 12, 30, 1), { x: 10, y: 30, side: 'left' });
assert.deepEqual(snapWall({ x: 10, y: 10 }, 40, 12, 1), { x: 40, y: 10, side: 'down' });
assert.deepEqual(snapWall({ x: 10, y: 10 }, 40, 12, 3), { x: 40, y: 10, side: 'up' });
for (const n of [0, 1, 2, 3]) assert.deepEqual(quarter(...quarter(3, 5, n), -n), [3, 5], `turned ${n} and back`);
assert.deepEqual(slideWall({ x: 40, y: 10 }, { x: 10, y: 10 }, 12, 18), { x: 40, y: 18 }, 'a wall beside its station follows it up and down');
assert.deepEqual(slideWall({ x: 10, y: 40 }, { x: 10, y: 10 }, 12, 18), { x: 12, y: 40 }, 'one below follows it across');
assert.equal(area([[0, 0], [10, 0], [10, 10], [0, 10]]), 100);

// a sketch is picked by its own id, a scan placed before as ever
assert.deepEqual(parseScanRef(placedRef({ trip: '', path: 'p.png', piece: 1000, sketch: 'x9' }, 'map')), { trip: SKETCH, view: 'map', path: 'x9' });
assert.equal(placedRef({ trip: 't', path: 'p.png', piece: 2 }, 'map'), scanRefId({ trip: 't', view: 'map', path: 'p.png|#2' }));

// its settings
const wrote: unknown[] = [];
const io = { setKind: (...a: unknown[]) => (wrote.push(a), 'ok'), setDone: (...a: unknown[]) => (wrote.push(a), 'ok'), setTurn: (...a: unknown[]) => (wrote.push(a), 'ok') };
const props = sketchProps(io, (s: any) => s.data);
const subject = (data: any) => ({ type: 'sketch', id: '1', data }) as any;
const p = (id: string) => props.find((q) => q.id === id)!;
assert.ok(!p('sketch.turn').applies(subject(sk('1', 'plan', ['A1', 'A2']))), 'two stations settle the turn');
assert.ok(p('sketch.turn').applies(subject(sk('1', 'plan', ['A1'], { state: { state: 'estimated' } }))));
assert.match(p('sketch.done').write(subject(sk('1', 'plan', ['A1'], { ready: false })), true), /^error/);
p('sketch.turn').write(subject(sk('1', 'plan', ['A1'])), 90);
assert.deepEqual(wrote, [['1', Math.PI / 2]]);

// the bend is the engine's own: the same numbers as `BEND` in crates/cave-wasm/src/sketches.rs
const w = { src: [[100, 100], [300, 120], [520, 90], [700, 260]] as [number, number][], dst: [[0, 0], [9, -1.5], [20, 1], [27, -9]] as [number, number][] };
const want = [[-2.220226506613535, 2.8452757103586426], [9, -1.5], [14.476994087860463, -5.00256700585718], [34.899500930034876, -29.990535829006497]];
[[50, 40], [300, 120], [410, 200], [900, 700]].forEach(([x, y], i) => warpAt(w, x, y).forEach((v, j) => assert.ok(Math.abs(v - want[i][j]) < 1e-9, `${x},${y}: ${v}`)));
console.log('place: ok');
