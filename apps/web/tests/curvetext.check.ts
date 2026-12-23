// Text along a curve (spec 2026-12-23-sheet-words-ink-design W1): centred, upright, spread by spacing, overrunning
// evenly at both ends.
import { layoutCurveText } from '../src/lib/curve-text.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
const near = (a: number, b: number, e = 1e-6) => Math.abs(a - b) < e;
const ten = () => 10;

// Straight line, left to right: 3 letters of 10 px centred on a 100 px line sit at 40, 50, 60.
{
  const g = layoutCurveText([{ x: 0, y: 0 }, { x: 100, y: 0 }], 'ABC', ten, 0, 0);
  ok(g.length === 3, 'one glyph per letter');
  ok(near(g[0].x, 40) && near(g[1].x, 50) && near(g[2].x, 60), 'centred on a straight line');
  ok(g.every((p) => near(p.y, 0) && near(p.angle, 0)), 'on the line, level');
  ok(g.map((p) => p.ch).join('') === 'ABC', 'letters kept in order');
}

// Reversed line: drawn right to left, the text still reads left to right and stays upright.
{
  const g = layoutCurveText([{ x: 100, y: 0 }, { x: 0, y: 0 }], 'ABC', ten, 0, 0);
  ok(near(g[0].x, 40) && near(g[2].x, 60), 'reversed curve is walked backwards');
  ok(g.every((p) => near(p.angle, 0)), 'reversed curve stays upright');
}

// Arc: a half circle bulging up (canvas y down), radius 100, centre (0, 0), from (-100, 0) over (0, -100) to (100, 0).
{
  const pts = [];
  for (let i = 0; i <= 180; i++) {
    const a = Math.PI + (i * Math.PI) / 180;
    pts.push({ x: 100 * Math.cos(a), y: 100 * Math.sin(a) });
  }
  const g = layoutCurveText(pts, 'ABC', ten, 0, 0);
  ok(near(g[1].x, 0, 0.5) && near(g[1].y, -100, 0.5), 'middle letter sits at the top of the arc');
  ok(near(g[1].angle, 0, 0.02), 'level at the top');
  ok(g[0].angle < 0 && g[2].angle > 0, 'letters turn with the curve');
  ok(near(Math.hypot(g[0].x, g[0].y), 100, 0.5) && near(Math.hypot(g[2].x, g[2].y), 100, 0.5), 'letters stay on the arc');
  ok(near(g[0].x, -g[2].x, 0.5), 'symmetric about the middle');
}

// Overrun: 10 letters (100 px) on a 40 px line run 30 px past each end along the line.
{
  const g = layoutCurveText([{ x: 0, y: 0 }, { x: 40, y: 0 }], 'ABCDEFGHIJ', ten);
  ok(near(g[0].x, -25) && near(g[9].x, 65), 'overruns evenly at both ends (no spreading when longer than the curve)');
  ok(near(g[0].x + g[9].x, 40), 'still centred');
}

// Spacing: 5 px between letters widens the run to 40 px.
{
  const g = layoutCurveText([{ x: 0, y: 0 }, { x: 100, y: 0 }], 'ABC', ten, 5, 0);
  ok(near(g[0].x, 35) && near(g[1].x, 50) && near(g[2].x, 65), 'spread by the spacing');
}

// Spread along the passage (the default): a short name on a long curve spans about 90% of it, centred.
{
  const g = layoutCurveText([{ x: 0, y: 0 }, { x: 1000, y: 0 }], 'ABCD', ten);
  const span = g[3].x + 5 - (g[0].x - 5); // outer edges of the first and last letters
  ok(near(span, 900), `a short name spans 90% of the curve, got ${span}`);
  ok(near(g[0].x - 5, 50) && near(g[3].x + 5, 950), 'spread name is centred');
  ok(near(g[1].x - g[0].x, g[2].x - g[1].x) && near(g[2].x - g[1].x, g[3].x - g[2].x), 'spread evenly');
}
// A spread name on the arc still stays on the arc and level at its middle.
{
  const pts = [];
  for (let i = 0; i <= 180; i++) {
    const a = Math.PI + (i * Math.PI) / 180;
    pts.push({ x: 100 * Math.cos(a), y: 100 * Math.sin(a) });
  }
  const g = layoutCurveText(pts, 'ABC', ten);
  ok(g.every((p) => near(Math.hypot(p.x, p.y), 100, 0.5)) && near(g[1].angle, 0, 0.02), 'spread along the arc');
}
// The Spacing setting is the least gap: wider than the spread, it wins (and the name may overrun).
{
  const g = layoutCurveText([{ x: 0, y: 0 }, { x: 100, y: 0 }], 'ABC', ten, 60);
  ok(near(g[1].x - g[0].x, 70) && near(g[1].x, 50), 'spacing above the spread is kept');
  const h = layoutCurveText([{ x: 0, y: 0 }, { x: 100, y: 0 }], 'ABC', ten, 5);
  ok(near(h[0].x - 5, 5) && near(h[2].x + 5, 95), 'spacing below the spread gives way to it');
}
// A single letter sits in the middle.
{
  const g = layoutCurveText([{ x: 0, y: 0 }, { x: 100, y: 0 }], 'A', ten);
  ok(g.length === 1 && near(g[0].x, 50), 'one letter is centred');
}

// Degenerate input.
ok(layoutCurveText([{ x: 0, y: 0 }, { x: 0, y: 0 }], 'A', ten).length === 0, 'a curve with no length gives nothing');
ok(layoutCurveText([{ x: 0, y: 0 }, { x: 9, y: 0 }], '', ten).length === 0, 'no text gives nothing');

if (bad) process.exit(1);
console.log('curve text ok');
