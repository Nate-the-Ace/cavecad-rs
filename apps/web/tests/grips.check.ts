import { gripAt, gripItems, gripsOf, registerGripAction, registerGripKind, startAction, type Grip } from '../src/lib/grips.ts';
import { boxGlyph, glyphIds, glyphOf, hitsGlyph, registerGlyph } from '../src/lib/grip-glyphs.ts';
import type { Pt } from '../src/lib/spline.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};
const flat = (p: number[][]) => p.map((q) => q.join(',')).join(' ');

// where the grips are
const line: Pt[] = [[0, 0], [100, 0], [200, 0]];
let g = gripsOf(line, false);
const verts = g.filter((k) => k.kind === 'vertex');
const mids = g.filter((k) => k.kind === 'mid');
ok(verts.length === 3 && mids.length === 2, 'a square on each fit point, a bar on each stretch between');
ok(verts[0].end && verts[2].end && !verts[1].end, 'the ends of an open line are ends');
ok(Math.abs(mids[0].at[0] - 50) < 1e-6 && Math.abs(mids[0].at[1]) < 1e-6 && Math.abs(mids[0].angle) < 1e-6 && mids[0].glyph === 'bar' && verts[0].glyph === 'square', 'a bar sits on the middle of its stretch, lying along it');
g = gripsOf([[0, 0], [100, 0], [100, 100]], true);
ok(g.filter((k) => k.kind === 'mid').length === 3 && g.filter((k) => k.kind === 'vertex').every((k) => !k.end), 'a loop has a bar on the stretch back to its start, and no ends');
const bowed = gripsOf([[0, 0], [100, 80], [200, 0]], false).filter((k) => k.kind === 'mid')[0];
ok(Math.abs(bowed.at[0] - 50) > 0.01 || Math.abs(bowed.at[1] - 40) > 0.01, 'a bar on a curved stretch sits on the curve, not on the chord');
ok(gripsOf([[0, 0], [20, 0]], false).filter((k) => k.kind === 'mid').length === 0, 'a stretch too short for a bar has none');
ok(gripsOf([[0, 0], [100, 0]], false, true).every((k) => k.kind === 'vertex'), 'a symbol has only its own points');
ok(gripsOf([[0, 0], [100, 0]], false).filter((k) => k.kind === 'mid').length === 1, 'two points: one straight stretch, one bar');

// which grip is under the pointer
g = gripsOf(line, false);
ok(gripAt(g, 101, 2, 10)?.kind === 'vertex' && gripAt(g, 101, 2, 10)?.index === 1, 'a vertex within reach');
ok(gripAt(g, 55, 1, 10)?.kind === 'mid' && gripAt(g, 55, 1, 10)?.index === 0, 'a bar along its length');
ok(gripAt(g, 50, 14, 10) === null && gripAt(g, 75, 0, 10) === null, 'not beside the bar, nor past its end');
ok(gripAt(g, 92, 0, 10)?.kind === 'vertex', 'a vertex wins over a bar');

// the menus
const names = (grip: Grip, n: number, closed: boolean) => gripItems(grip, n, closed).map((i) => i.id).join();
ok(names(verts[0], 3, false) === 'stretch,extend,add,remove', 'an end: Stretch, Extend, Add vertex, Remove vertex');
ok(names(verts[1], 3, false) === 'stretch,add,remove', 'a vertex in the middle has no Extend');
ok(names(verts[0], 2, false) === 'stretch,extend,add', 'a two-point line keeps both its points');
ok(names({ kind: 'vertex', glyph: 'square', index: 0, at: [0, 0], angle: 0, end: false }, 3, true) === 'stretch,add', 'a three-point loop keeps all three');
ok(names(mids[0], 3, false) === 'add,straighten', 'a midpoint on a curved stretch: Add vertex, Make straight');
ok(names({ ...mids[0], straight: true }, 3, false) === 'add,curve', 'on a straight stretch: Add vertex, Make curved');
ok(gripItems(verts[0], 3, false).every((i) => i.label && i.hint), 'every item says what it does');

// what each does to the line
const fit = { points: [[0, 0], [10, 0], [20, 0]] as Pt[], widths: [1, 2, 3] };
let r = startAction('extend', { kind: 'vertex', glyph: 'square', index: 2, at: [0, 0], angle: 0, end: true }, fit, false, [30, 5]);
ok(flat(r.fit.points) === '0,0 10,0 20,0 30,5' && r.follow === 3 && r.fit.widths?.join() === '1,2,3,3', 'Extend at the end: the end stays, a new point follows the pointer beyond it');
r = startAction('extend', { kind: 'vertex', glyph: 'square', index: 0, at: [0, 0], angle: 0, end: true }, fit, false, [-5, 5]);
ok(flat(r.fit.points) === '-5,5 0,0 10,0 20,0' && r.follow === 0 && r.fit.widths?.join() === '1,1,2,3', 'Extend at the start: the new point goes in front');
r = startAction('add', { kind: 'mid', glyph: 'bar', index: 0, at: [0, 0], angle: 0, end: false }, fit, false, [5, 4]);
ok(flat(r.fit.points) === '0,0 5,4 10,0 20,0' && r.follow === 1 && r.fit.widths?.join() === '1,1.5,2,3', 'Add at a midpoint: on that stretch, its weight between its neighbours');
r = startAction('add', { kind: 'vertex', glyph: 'square', index: 1, at: [0, 0], angle: 0, end: false }, fit, false, [15, 4]);
ok(flat(r.fit.points) === '0,0 10,0 15,4 20,0' && r.follow === 2, 'Add at a vertex: towards the next point');
r = startAction('add', { kind: 'vertex', glyph: 'square', index: 2, at: [0, 0], angle: 0, end: true }, fit, false, [15, 4]);
ok(flat(r.fit.points) === '0,0 10,0 15,4 20,0' && r.follow === 2, 'Add at the last vertex: towards the one before');
r = startAction('add', { kind: 'mid', glyph: 'bar', index: 2, at: [0, 0], angle: 0, end: false }, fit, true, [10, -9]);
ok(flat(r.fit.points) === '0,0 10,0 20,0 10,-9' && r.follow === 3 && r.fit.widths?.join() === '1,2,3,2', 'Add on a loop\'s closing stretch');
r = startAction('remove', { kind: 'vertex', glyph: 'square', index: 1, at: [0, 0], angle: 0, end: false }, fit, false, [0, 0]);
ok(flat(r.fit.points) === '0,0 20,0' && r.follow === -1 && r.fit.widths?.join() === '1,3', 'Remove takes the vertex and its weight out');
r = startAction('remove', { kind: 'vertex', glyph: 'square', index: 0, at: [0, 0], angle: 0, end: true }, { points: [[0, 0], [1, 0]] as Pt[], widths: null }, false, [0, 0]);
ok(r.fit.points.length === 2, 'Remove never leaves less than a line');
r = startAction('stretch', { kind: 'vertex', glyph: 'square', index: 1, at: [0, 0], angle: 0, end: false }, fit, false, [0, 0]);
ok(flat(r.fit.points) === flat(fit.points) && r.follow === 1, 'Stretch picks the vertex up as it is');
ok(flat(fit.points) === '0,0 10,0 20,0' && fit.widths.join() === '1,2,3', 'the line handed in is left as it was');
const r3 = startAction('extend', { kind: 'vertex', glyph: 'square', index: 1, at: [0, 0], angle: 0, end: true }, { points: [[0, 0, 7], [10, 0, 7]], widths: null }, false, [20, 0, 7]);
ok(flat(r3.fit.points) === '0,0,7 10,0,7 20,0,7', 'the Map\'s points keep their height');

// straight stretches
const bend: Pt[] = [[0, 0], [100, 80], [200, 0]];
const curvedMid = gripsOf(bend, false).filter((k) => k.kind === 'mid')[0];
const straightMid = gripsOf(bend, false, false, '100').filter((k) => k.kind === 'mid')[0];
ok(!curvedMid.straight && straightMid.straight === true, 'a bar knows whether its stretch is straight');
ok(Math.abs(straightMid.at[0] - 50) < 1e-9 && Math.abs(straightMid.at[1] - 40) < 1e-9, 'the bar of a straight stretch sits on the chord');
ok(Math.hypot(curvedMid.at[0] - 50, curvedMid.at[1] - 40) > 0.01, 'the bar of a curved one sits on the curve');
const midOf = (index: number, straight = false): Grip => ({ kind: 'mid', glyph: 'bar', index, at: [0, 0], angle: 0, end: false, straight });
let st = startAction('straighten', midOf(1), fit, false, [0, 0]);
ok(st.follow === -1 && st.fit.straight === '010' && flat(st.fit.points) === flat(fit.points), 'Make straight marks that stretch and moves nothing');
st = startAction('curve', midOf(1, true), { ...fit, straight: '010' }, false, [0, 0]);
ok(st.fit.straight === '', 'Make curved takes the mark off; none left is stored as nothing');
ok(startAction('straighten', midOf(1, true), { ...fit, straight: '010' }, false, [0, 0]).fit.straight === '010', 'a straight stretch is not offered Make straight');
const marked = { ...fit, straight: '100' };
st = startAction('add', midOf(0, true), marked, false, [5, 4]);
ok(st.fit.straight === '1100', 'a vertex added on a straight stretch leaves both halves straight');
st = startAction('add', midOf(1), marked, false, [15, 4]);
ok(st.fit.straight === '1000', 'one added on a curved stretch leaves the straight one where it was');
st = startAction('extend', { kind: 'vertex', glyph: 'square', index: 0, at: [0, 0], angle: 0, end: true }, marked, false, [-5, 5]);
ok(st.fit.straight === '0100', 'Extend at the start shifts the marks with the points; the new stretch is curved');
st = startAction('extend', { kind: 'vertex', glyph: 'square', index: 2, at: [0, 0], angle: 0, end: true }, marked, false, [30, 5]);
ok(st.fit.straight === '1000', 'Extend at the end adds a curved stretch');
st = startAction('remove', { kind: 'vertex', glyph: 'square', index: 1, at: [0, 0], angle: 0, end: false }, { ...fit, straight: '110' }, false, [0, 0]);
ok(st.fit.straight === '10', 'two straight stretches joined by Remove are one straight stretch');
st = startAction('remove', { kind: 'vertex', glyph: 'square', index: 1, at: [0, 0], angle: 0, end: false }, marked, false, [0, 0]);
ok(st.fit.straight === '', 'a straight and a curved one joined are curved');
ok(startAction('stretch', { kind: 'vertex', glyph: 'square', index: 1, at: [0, 0], angle: 0, end: false }, marked, false, [0, 0]).fit.straight === '100', 'Stretch keeps the marks');
ok(startAction('straighten', midOf(0), { ...fit, straight: '10' }, false, [0, 0]).fit.straight === '100', 'marks that do not fit the points are taken as none');

// the glyph library
ok(['square', 'bar', 'circle', 'diamond', 'triangle'].every((id) => glyphIds().includes(id)), 'the library starts with its glyphs');
ok(glyphOf('bar').halfLength > glyphOf('square').halfLength && glyphOf('no-such').id === 'square', 'the bar is wider than the square; an unknown glyph is the square, never nothing');
ok(hitsGlyph('bar', [50, 50], Math.PI / 2, 50, 58, 0) && !hitsGlyph('bar', [50, 50], Math.PI / 2, 58, 50, 0), 'a turned bar is pressed along its own length');
ok(hitsGlyph('circle', [0, 0], 0, 3, 3, 0) && !hitsGlyph('circle', [0, 0], 0, 5, 5, 0) && hitsGlyph('circle', [0, 0], 0, 5, 5, 3), 'slack widens what counts as a press');

// plugging more in: a glyph, a kind of grip that wears it, and a menu action for it
registerGlyph(boxGlyph('test-flag', 3, 8));
registerGripKind({ id: 'test-start', order: 5, place: ({ screen }) => [{ kind: 'test-start', glyph: 'test-flag', index: 0, at: [screen[0][0], screen[0][1] - 30], angle: 0, end: false }] });
registerGripAction({ id: 'test-flip', label: 'Reverse', hint: 'Turn the line round', order: 50, offered: (grip) => grip.kind === 'test-start', start: (_grip, fit) => ({ fit: { points: [...fit.points].reverse(), widths: fit.widths ? [...fit.widths].reverse() : null }, follow: -1 }) });
const plugged = gripsOf(line, false);
const flag = plugged.find((k) => k.kind === 'test-start')!;
ok(!!flag && gripAt(plugged, 0, -30, 10)?.kind === 'test-start', 'a registered kind of grip is placed and can be pressed');
ok(gripItems(flag, 3, false).map((i) => i.id).join() === 'test-flip' && names(verts[1], 3, false) === 'stretch,add,remove', 'its menu has its own action; the other grips are as they were');
ok(flat(startAction('test-flip', flag, fit, false, [0, 0]).fit.points) === '20,0 10,0 0,0', 'and the action does its work');
ok(startAction('test-flip', verts[0], fit, false, [0, 0]).follow === -1 && flat(startAction('test-flip', verts[0], fit, false, [0, 0]).fit.points) === flat(fit.points), 'an action a grip does not offer changes nothing');

console.log(bad ? 'FAILED' : 'grip checks ok');
process.exit(bad ? 1 : 0);
