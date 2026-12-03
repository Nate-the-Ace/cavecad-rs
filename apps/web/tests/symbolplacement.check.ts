// How a press and a drag place a symbol (src/lib/symbol-placement.ts).
import { readFileSync } from 'node:fs';
import { GROWS, anchorAndTip, placeSymbol, type Pt } from '../src/lib/symbol-placement.ts';
import type { Prim } from '../src/lib/symbols.ts';

const ok = (c: boolean, what: string) => {
  if (!c) throw new Error(what);
};
const near = (a: Pt, b: Pt, what: string, tol = 1e-9) => {
  if (Math.hypot(a[0] - b[0], a[1] - b[1]) > tol) throw new Error(`${what}: got ${a}, wanted ${b}`);
};
/** Where a drawing point lands for a symbol stored as [origin, aim]: cave-symbols' `placed`, point by point. */
const land = ([o, a]: [Pt, Pt], p: Pt): Pt => {
  const dx = a[0] - o[0];
  const dy = a[1] - o[1];
  const r = Math.hypot(dx, dy);
  const ux = dx / r;
  const uy = dy / r;
  return [o[0] + r * (p[0] * uy + p[1] * ux), o[1] + r * (-p[0] * ux + p[1] * uy)];
};

const symbols: { key: string; prims: Prim[] }[] = JSON.parse(readFileSync(new URL('../../../crates/cave-symbols/data/symbols.json', import.meta.url), 'utf8'));
const prims = (key: string) => symbols.find((s) => s.key === key)!.prims;

// every symbol the table names exists
for (const key of Object.keys(GROWS)) ok(symbols.some((s) => s.key === key), `${key} is a symbol`);

// a centre symbol is placed as before: the press is its origin, the release its aim
{
  const placed = placeSymbol('sym-pit', prims('sym-pit'), [3, 4], [3, 7], 1.5);
  near(placed[0], [3, 4], 'centre: origin on the press');
  near(placed[1], [3, 7], 'centre: aim on the release');
}

// a stalactite: pressed on the ceiling, dragged down to its tip
{
  const { anchor, tip } = anchorAndTip('sym-stalactite', prims('sym-stalactite'));
  ok(anchor[1] > tip[1], 'its anchor is its top');
  const placed = placeSymbol('sym-stalactite', prims('sym-stalactite'), [10, 20], [10, 16], 1.5);
  near(land(placed, anchor), [10, 20], 'top on the press');
  near(land(placed, tip), [10, 16], 'tip on the release');
  ok(placed[1][1] > placed[0][1], 'it hangs: its up is still up');
  // dragged sideways it leans that way, still hanging from the press
  const leaning = placeSymbol('sym-stalactite', prims('sym-stalactite'), [0, 0], [3, -4], 1.5);
  near(land(leaning, anchor), [0, 0], 'leaning: top on the press');
  near(land(leaning, tip), [3, -4], 'leaning: tip on the release');
}

// tapped (no drag): the given size, its usual way up, hanging from where it was tapped
{
  const placed = placeSymbol('sym-stalactite', prims('sym-stalactite'), [5, 5], null, 2);
  const { anchor, tip } = anchorAndTip('sym-stalactite', prims('sym-stalactite'));
  near(land(placed, anchor), [5, 5], 'tapped: top on the tap');
  ok(land(placed, tip)[1] < 5, 'tapped: it hangs down');
  near(placed[1], [placed[0][0], placed[0][1] + 2], 'tapped: radius is the size, up is up');
  const standing = placeSymbol('sym-stalagmite', prims('sym-stalagmite'), [5, 5], null, 2);
  ok(land(standing, anchorAndTip('sym-stalagmite', prims('sym-stalagmite')).tip)[1] > 5, 'a tapped stalagmite stands up');
}

// a column spans floor to ceiling
{
  const placed = placeSymbol('sym-column', prims('sym-column'), [0, 0], [0, 6], 1.5);
  const { anchor, tip } = anchorAndTip('sym-column', prims('sym-column'));
  near(land(placed, anchor), [0, 0], 'column foot on the floor');
  near(land(placed, tip), [0, 6], 'column top on the ceiling');
}

// an arrow drawn pointing right now points along the drag (it used to point across it)
{
  const placed = placeSymbol('sym-flow-arrow', prims('sym-flow-arrow'), [0, 0], [0, 8], 1.5);
  const { anchor, tip } = anchorAndTip('sym-flow-arrow', prims('sym-flow-arrow'));
  near(land(placed, anchor), [0, 0], 'arrow tail on the press');
  near(land(placed, tip), [0, 8], 'arrow head on the release');
}

// a passage end is pressed at its bar (the wall) and dragged back into the passage
{
  const { anchor, tip } = anchorAndTip('sym-low-end', prims('sym-low-end'));
  ok(anchor[0] > tip[0], 'pressed at the bar on its right');
}

// text and leaders have no drawing: the old way
{
  const placed = placeSymbol('text', undefined, [1, 1], [1, 3], 1.5);
  near(placed[0], [1, 1], 'text origin on the press');
  near(placed[1], [1, 3], 'text aim on the release');
}

console.log('symbol placement checks ok');
