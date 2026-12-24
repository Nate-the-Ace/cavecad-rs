import { leaderEnd, glyphCurves } from '../src/lib/section-glyph.ts';
import { inkCurve, inkStrength, taperWidths } from '../src/lib/hand-ink.ts';
let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
// a square drawing at x 100..120, y 0..20 (screen), as one closed-ish stroke
const sq = [[0, 0], [20, 0], [20, 20], [0, 20], [0, 0]] as [number, number][];
const curves = glyphCurves([{ points: sq, widths: null }], (u, v) => [100 + u, v]);
// the station is to the left: the leader stops on the nearer (left) side of the shell, not inside
const left = leaderEnd([0, 10], curves);
ok(left.end[0] > 95 && left.end[0] < 105, `ends at the left edge, got ${left.end}`);
ok(Math.abs(left.centre[0] - 110) < 1.5 && Math.abs(left.centre[1] - 10) < 1.5, `centre ${left.centre}`);
ok(left.below[1] > 20, 'label sits under the drawing');
// from the right it stops at the right edge
const right = leaderEnd([300, 10], curves);
ok(right.end[0] > 115 && right.end[0] < 125, `ends at the right edge, got ${right.end}`);
// a leader that would miss every stroke (open gap in the drawing) still ends on the drawing
const open = glyphCurves([{ points: [[0, 0], [0, 20]], widths: null }, { points: [[20, 0], [20, 20]], widths: null }], (u, v) => [100 + u, v]);
const miss = leaderEnd([0, 10], open);
ok(Number.isFinite(miss.end[0]) && miss.end[0] > 95 && miss.end[0] < 125, `nearest stroke, got ${miss.end}`);
ok(leaderEnd([5, 5], []).end[0] === 5, 'no strokes: nothing to end on');
// Tapered ends (sheets): an open 20 mm line with 4 mm tapers is at full width in the middle and nearly nothing at its ends.
{
  const line = Array.from({ length: 21 }, (_, i) => [i * 10, 0] as [number, number]); // 10 px per mm
  const w = taperWidths(line, null, 10, 4, false)!;
  ok(w[10] === 1 && w[0] > 0 && w[0] < 0.05 && w[20] < 0.05, `taper thins both ends, got ${w[0]}, ${w[10]}, ${w[20]}`);
  ok(Math.abs(w[2] - w[18]) < 1e-9 && w[2] < w[4], 'taper is even at both ends and grows inward');
  ok(taperWidths(line, null, 10, 4, true) === null, 'a closed outline never tapers');
  ok(taperWidths(line, null, 10, 0, false) === null, 'no taper set: unchanged');
  const lifted = taperWidths(line, line.map((_, i) => (i === 10 ? 0 : 1)), 10, 4, false)!;
  ok(lifted[10] === 0, 'a lifted pen stays lifted');
  // ink strengths: 0.5 is today's look, 0 none, 1 twice
  const s = inkStrength({ wobble: 0, swell: 0.5, taper: 1 });
  ok(s.wobble === 0 && s.swell === 1 && s.taper === 2, `ink strengths scale by strength / 0.5, got ${JSON.stringify(s)}`);
  ok(inkStrength(null).wobble === 1 && inkStrength({ wobble: NaN }).wobble === 1 && inkStrength({ swell: 9 }).swell === 2, 'unreadable ink is the usual look, held to 0..1');
  const flat = inkCurve(line, null, 'a', 10, false, { wobble: 0, swell: 0, taper: 0 });
  ok(flat.pts.every((p) => Math.abs(p[1]) < 1e-9) && flat.widths.every((x) => x === 1 || x === 0), 'no wobble, swell or taper leaves the line as it is');
  const today = inkCurve(line, null, 'a', 10, false);
  const same = inkCurve(line, null, 'a', 10, false, inkStrength({ wobble: 0.5, swell: 0.5, taper: 0.5 }));
  ok(today.pts.every((p, i) => p[1] === same.pts[i][1]) && today.widths.every((x, i) => x === same.widths[i]), '0.5 strengths draw today\'s look');
}
console.log(bad ? 'FAILED' : 'glyph checks ok');
process.exit(bad ? 1 : 0);
