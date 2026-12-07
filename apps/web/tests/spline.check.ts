import { straightFlags, straightText, insideCurve, resample, FIT_SPACING, simplify, smooth, fitStroke, nearestPoint, distanceToCurve, insertionAt, refit, detailFraction } from '../src/lib/spline.ts';
let bad = 0; const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
// a dense arc simplifies to a handful of points that stay within tolerance
const arc = Array.from({ length: 200 }, (_, i) => [i, Math.sin(i / 200 * Math.PI) * 40] as [number, number]);
const s = simplify(arc, arc.map(() => 1), 0.8);
ok(s.pts.length < 30 && s.pts.length >= 4, `fit points ${s.pts.length}`);
ok(s.pts[0] === arc[0] && s.pts[s.pts.length-1] === arc[199], 'ends kept');
ok(s.widths!.length === s.pts.length, 'widths follow');
for (const p of arc) ok(distanceToCurve(s.pts, p[0], p[1]) < 1.5, 'curve stays near the drawing');
// a straight line collapses to its ends
ok(simplify([[0,0],[1,1],[2,2],[3,3]], null, 0.1).pts.length === 2, 'straight is two points');
// the spline passes through every fit point
const fit: [number,number][] = [[0,0],[10,5],[20,0],[30,8]];
const c = smooth(fit, null, 10).pts;
for (const f of fit) ok(c.some(p => Math.hypot(p[0]-f[0], p[1]-f[1]) < 1e-9), `passes through ${f}`);
ok(smooth([[0,0],[5,5]]).pts.length === 2, 'two points stay straight');
ok(nearestPoint(fit, 11, 4, 3) === 1 && nearestPoint(fit, 100, 100, 3) === -1, 'nearest point');
ok(insertionAt(fit, 15, 4).index === 2, 'insertion span');
// duplicated points do not break the spline
ok(smooth([[0,0],[0,0],[5,5],[10,0]]).pts.every(p => Number.isFinite(p[0]) && Number.isFinite(p[1])), 'finite with duplicates');
// a closed curve returns to its start and passes through every fit point
const loop: [number,number][] = [[0,0],[20,0],[20,20],[0,20]];
const lc = smooth(loop, null, 10, true).pts;
ok(Math.hypot(lc[lc.length-1][0]-lc[0][0], lc[lc.length-1][1]-lc[0][1]) < 1e-9, 'a closed curve ends where it began');
for (const f of loop) ok(lc.some(p => Math.hypot(p[0]-f[0], p[1]-f[1]) < 1e-9), `closed passes through ${f}`);
ok(lc.length === 4*10 + 1, `four spans, got ${lc.length}`);
ok(distanceToCurve(loop, 10, 0, true) < 3 && distanceToCurve(loop, 0, 10, true) < 3, 'the closing span is part of the curve');
ok(distanceToCurve(loop, 0, 10, false) > 5, 'an open curve has no closing span');
ok(insertionAt(loop, 0, 10, true).index === 4, 'a point added on the closing span goes at the end');
ok(fitStroke([[0,0],[10,0],[20,0],[20,10],[20,20],[10,20],[0,20],[0,10],[0,1]], null, 1, true).pts.length === 4, 'closed fit drops the point beside the start');
// re-fitting a drawn line at another detail
const wave: [number, number][] = Array.from({ length: 14 }, (_, i) => [i * 10, Math.sin(i / 2) * 20]);
const lo = refit(wave, wave.map(() => 1), false, 1), hi = refit(wave, wave.map(() => 1), false, 10), mid = refit(wave, null, false, 5);
ok(lo.pts.length < hi.pts.length, `low detail has fewer points (${lo.pts.length} vs ${hi.pts.length})`);
ok(lo.pts.length <= mid.pts.length && mid.pts.length <= hi.pts.length, 'detail only ever adds points');
ok(lo.pts[0][0] === 0 && hi.pts[hi.pts.length - 1][0] === 130, 'the ends stay');
ok(lo.widths!.length === lo.pts.length && mid.widths === null, 'pen weights follow the points, and stay absent when there were none');
const curveOf = (p: [number, number][], closed = false) => smooth(p, null, 10, closed).pts;
const original = curveOf(wave);
const refitted = curveOf(hi.pts);
let worst = 0; for (const q of original) worst = Math.max(worst, distanceToCurve(hi.pts, q[0], q[1]));
ok(worst < 130 * 1.2 * detailFraction(10) * 3, `detail 10 stays on the curve (off by ${worst.toFixed(3)})`);
void refitted;
ok(refit([[0,0],[5,5]], null, false, 5).pts.length === 2, 'a two point line is left alone');
const ring: [number, number][] = Array.from({ length: 12 }, (_, i) => [Math.cos(i / 12 * 2 * Math.PI) * 50, Math.sin(i / 12 * 2 * Math.PI) * 50]);
const rl = refit(ring, null, true, 2), rh = refit(ring, null, true, 9);
ok(rl.pts.length >= 3 && rl.pts.length <= rh.pts.length, `a closed loop keeps at least three points (${rl.pts.length}, ${rh.pts.length})`);
ok(Math.hypot(rh.pts[0][0] - rh.pts[rh.pts.length - 1][0], rh.pts[0][1] - rh.pts[rh.pts.length - 1][1]) > 1e-6, 'a closed loop does not repeat its first point');
ok(detailFraction(1) > detailFraction(5) && detailFraction(5) > detailFraction(10) && detailFraction(0) === detailFraction(1) && detailFraction(99) === detailFraction(10), 'detail runs from loose to tight, clamped');
// fine fit: a point every 0.1 ft, straight runs merged
{
  const sp = FIT_SPACING;
  const line: [number, number][] = [[0, 0], [sp * 3.4, 0], [sp * 10, 0]];
  const r = resample(line, null, sp);
  ok(r.pts.length === 11 && Math.abs(r.pts[10][0] - sp * 10) < 1e-9, `resample gives a point every spacing (${r.pts.length})`);
  const w = resample([[0, 0], [sp * 4, 0]], [1, 5], sp);
  ok(w.widths!.length === w.pts.length && Math.abs(w.widths![2] - 3) < 1e-9, 'pen weights interpolate');
  ok(fitStroke(line, null, 5, false, sp).pts.length === 2, 'a straight stroke still collapses to its ends');
  const bend: [number, number][] = Array.from({ length: 400 }, (_, i) => [i * sp * 0.4, Math.sin(i * 0.05) * sp * 6]);
  const coarse = fitStroke(bend, null, sp * 3, false), fine = fitStroke(bend, null, sp * 3, false, sp);
  ok(fine.pts.length > coarse.pts.length * 2, `fine fit keeps far more points (${fine.pts.length} vs ${coarse.pts.length})`);
  let off = 0; for (const q of bend) off = Math.max(off, distanceToCurve(fine.pts, q[0], q[1]));
  ok(off < sp * 0.5, `and follows the hand closely (off by ${(off / sp).toFixed(2)} spacings)`);
  const ringStroke: [number, number][] = Array.from({ length: 300 }, (_, i) => [Math.cos(i / 299 * 2 * Math.PI) * 0.5, Math.sin(i / 299 * 2 * Math.PI) * 0.5]);
  const rf = fitStroke(ringStroke, null, 0.05, true, sp);
  ok(Math.hypot(rf.pts[0][0] - rf.pts[rf.pts.length - 1][0], rf.pts[0][1] - rf.pts[rf.pts.length - 1][1]) > sp * 0.5, 'a closed stroke drops the point beside its start');
}
// straight stretches: the marked ones lie on their chord, the others stay the curve; the sample count does not change
{
  const pts: [number, number][] = [[0, 0], [3, 2], [5, -1], [9, 4]];
  const curved = smooth(pts, null, 10, false).pts;
  const mixed = smooth(pts, null, 10, false, '0100').pts;
  ok(mixed.length === curved.length, 'the same number of samples, so sample i * per is still fit point i');
  ok(Array.from({ length: 11 }, (_, s) => mixed[10 + s]).every((q, s) => Math.abs(q[0] - (3 + (2 * s) / 10)) < 1e-12 && Math.abs(q[1] - (2 - (3 * s) / 10)) < 1e-12), 'a straight stretch is its chord, evenly sampled');
  ok(mixed.slice(0, 10).every((q, i) => q[0] === curved[i][0] && q[1] === curved[i][1]) && mixed.slice(21).every((q, i) => q[0] === curved[21 + i][0] && q[1] === curved[21 + i][1]), 'the other stretches are the curve they were');
  ok(Math.hypot(curved[15][0] - 4, curved[15][1] - 0.5) > 1e-3, 'and the curve does leave the chord there');
  const w = smooth(pts, [1, 2, 4, 1], 10, false, '0100').widths!;
  ok(w.length === mixed.length && Math.abs(w[15] - 3) < 1e-12, 'pen weight runs evenly along a straight stretch');
  ok(smooth(pts, null, 10, false, '010').pts.every((q, i) => q[0] === curved[i][0] && q[1] === curved[i][1]), 'marks that do not fit the points are ignored');
  ok(straightFlags('0100', 4).join() === 'false,true,false,false' && straightFlags('01x0', 4).length === 0 && straightFlags(undefined, 4).length === 0, 'flags are read only from text that fits');
  ok(straightText([false, true, false]) === '010' && straightText([false, false]) === '', 'and written back; none is nothing');
  const sq: [number, number][] = [[0, 0], [4, 0], [4, 4], [0, 4]];
  const loop = smooth(sq, null, 4, true, '0001').pts;
  ok(loop.length === 17 && loop[14][0] === 0 && loop[14][1] === 2 && loop[16][0] === 0 && loop[16][1] === 0, 'a loop can have its closing stretch straight');
  ok(distanceToCurve(pts, 4, 0.5, false, '0100') < 1e-9 && distanceToCurve(pts, 4, 0.5, false) > 1e-3, 'a press is measured to the line as it is drawn');
  // a square with all four sides straight: its corners are inside the outline only when it is drawn straight
  ok(insideCurve(sq, 0.05, 0.05, '1111') && !insideCurve(sq, -0.3, 2, '1111') && insideCurve(sq, -0.3, 2), 'inside an area follows its straight sides');
}
console.log(bad ? 'FAILED' : 'spline checks ok'); process.exit(bad ? 1 : 0);
