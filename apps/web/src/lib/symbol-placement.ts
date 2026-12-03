// How a symbol is put down. A placed symbol is stored as two points, its origin and its aim (the aim says which way is
// up and how big: cave-symbols' `placed`), and that does not change. What changes is how a press and a drag become those
// two points: most symbols sit by their middle (press the middle, drag to its rim), but a stalactite is pressed where
// it hangs from and dragged to its tip, a column from floor to ceiling, an arrow from its tail to where it points.
//
// Each such symbol names the way it grows from where it is pressed, in its own drawing (y up): `down` hangs from its top,
// `up` stands on its base, `right` runs from its left end, `left` from its right end. The press lands on that end of the
// drawing and the release on the other, so the drag is the symbol's whole length and its direction. Pure numbers.

import type { Prim } from './symbols.ts';

export type Pt = [number, number];
/** Which way a symbol grows from the point it is pressed at, in its own drawing (y up). */
export type Grows = 'center' | 'up' | 'down' | 'right' | 'left';

/** The symbols that are not pressed by their middle. Anything else is `center` (press the middle, drag to the rim). */
export const GROWS: Readonly<Record<string, Grows>> = {
  // hang from the ceiling (or a hang point): press the top, drag down to the tip
  'sym-stalactite': 'down',
  'sym-uis-stalactite': 'down',
  'sym-soda-straw': 'down',
  'sym-uis-soda-straw': 'down',
  'sym-pendant': 'down',
  'sym-uis-curtain': 'down',
  'sym-drapery': 'down',
  'sym-drip-seep': 'down',
  'sym-root': 'down',
  'sym-siphon': 'down',
  'sym-cable-ladder': 'down',
  'sym-rope-drop': 'down',
  'sym-rebelay': 'down',
  // stand on the floor or grow from a wall: press the base, drag to the top; floor to ceiling for a column
  'sym-stalagmite': 'up',
  'sym-uis-stalagmite': 'up',
  'sym-column': 'up',
  'sym-uis-pillar': 'up',
  'sym-clay-tree': 'up',
  'sym-volcano': 'up',
  'sym-uis-cauliflower-calcite': 'up',
  'sym-gypsum-flower': 'up',
  'sym-helictite': 'up',
  'sym-uis-helictite': 'up',
  'sym-flute': 'up',
  'sym-uis-flute': 'up',
  'sym-karren': 'up',
  'sym-uis-karren': 'up',
  'sym-seed-germination': 'up',
  'sym-camp': 'up',
  'sym-uis-section-arrow': 'up',
  'sym-fixed-ladder': 'up',
  'sym-steps': 'up',
  // along a wall or across a passage: press one end, drag to the other
  'sym-rimstone-dam': 'right',
  'sym-uis-wall-calcite': 'right',
  'sym-uis-moonmilk': 'right',
  'sym-flowstone': 'right',
  'sym-bridge': 'right',
  'sym-handrail': 'right',
  'sym-walkway': 'right',
  'sym-joint-tick': 'right',
  'sym-usgs-falls': 'right',
  'sym-usgs-rapids': 'right',
  // arrows: press the tail, drag to where it points (these are drawn pointing right, so they no longer point across the drag)
  'sym-flow-arrow': 'right',
  'sym-spring': 'right',
  'sym-air-draught': 'right',
  'sym-section-marker': 'right',
  'sym-traverse-line': 'right',
  // arrows drawn pointing up (or down): tail first all the same
  'sym-uis-stream-flow': 'up',
  'sym-uis-seepage': 'up',
  'sym-uis-air-draught': 'up',
  'sym-uis-paleoflow': 'up',
  'sym-climb-arrow': 'up',
  'sym-entrance': 'up',
  'sym-uis-entrance-arrow': 'up',
  'sym-continuation': 'up',
  'sym-scallop': 'up',
  'sym-uis-inclined-joint': 'down',
  'sym-slope-tick': 'down',
  // passage ends: press at the wall (the bar), drag back into the passage
  'sym-low-end': 'left',
  'sym-narrow-end': 'left',
  'sym-breakdown-choke': 'left',
  'sym-clay-choke': 'left',
  'sym-flowstone-choke': 'left',
};

/** Which way `kind` grows from where it is pressed. */
export function growsOf(kind: string): Grows {
  return GROWS[kind] ?? 'center';
}

/** The drawing's extent (y up), or null for an empty drawing. */
function extent(prims: Prim[]): { x0: number; x1: number; y0: number; y1: number } | null {
  let x0 = Infinity;
  let x1 = -Infinity;
  let y0 = Infinity;
  let y1 = -Infinity;
  const add = (x: number, y: number) => {
    x0 = Math.min(x0, x);
    x1 = Math.max(x1, x);
    y0 = Math.min(y0, y);
    y1 = Math.max(y1, y);
  };
  for (const p of prims) {
    if (p.t === 'circle') {
      add(p.c[0] - p.r, p.c[1] - p.r);
      add(p.c[0] + p.r, p.c[1] + p.r);
    } else for (const q of p.pts) add(q[0], q[1]);
  }
  return x0 <= x1 ? { x0, x1, y0, y1 } : null;
}

/**
 * Where on its own drawing a symbol is pressed (`anchor`) and released (`tip`). A centre symbol is pressed at its origin
 * and released one unit up (the old way: the drag is its radius). The other end of the drawing's extent along the way
 * it grows; across it, on the origin when the drawing spans it, else through the drawing's middle.
 */
export function anchorAndTip(kind: string, prims: Prim[]): { anchor: Pt; tip: Pt } {
  const grows = growsOf(kind);
  const e = grows === 'center' ? null : extent(prims);
  if (!e) return { anchor: [0, 0], tip: [0, 1] };
  const midX = e.x0 <= 0 && e.x1 >= 0 ? 0 : (e.x0 + e.x1) / 2;
  const midY = e.y0 <= 0 && e.y1 >= 0 ? 0 : (e.y0 + e.y1) / 2;
  switch (grows) {
    case 'down':
      return { anchor: [midX, e.y1], tip: [midX, e.y0] };
    case 'up':
      return { anchor: [midX, e.y0], tip: [midX, e.y1] };
    case 'right':
      return { anchor: [e.x0, midY], tip: [e.x1, midY] };
    default:
      return { anchor: [e.x1, midY], tip: [e.x0, midY] };
  }
}

/**
 * The origin and aim to store for a symbol pressed at `press` and released at `release` (view units, y up). With no
 * drag (`release` null) it gets `size` as its radius and its usual way up (+y: north on the map, up in a profile), its
 * anchor on the press: a tapped stalactite hangs down from where it was tapped. Text and leaders (no drawing) keep the
 * old way: the press is the origin.
 */
export function placeSymbol(kind: string, prims: Prim[] | undefined, press: Pt, release: Pt | null, size: number): [Pt, Pt] {
  const { anchor, tip } = anchorAndTip(kind, prims ?? []);
  const dx = tip[0] - anchor[0];
  const dy = tip[1] - anchor[1];
  const dlen = Math.hypot(dx, dy);
  let r: number;
  let ux: number;
  let uy: number;
  const D = release ? [release[0] - press[0], release[1] - press[1]] : null;
  if (!D || Math.hypot(D[0], D[1]) < 1e-12 || dlen < 1e-12) {
    r = size;
    ux = 0;
    uy = 1;
  } else {
    // the drag is the anchor-to-tip span: its length sets the size and its direction the turn
    const Dlen = Math.hypot(D[0], D[1]);
    r = Dlen / dlen;
    // symbol coordinates map to the view by a rotation (x to the right of up, y to up) then a scale: the turn
    // that carries the drawing's anchor-to-tip direction onto the drag
    const turn = Math.atan2(D[1], D[0]) - Math.atan2(dy, dx);
    ux = -Math.sin(turn); // up is the drawing's +y (angle 90°) turned by `turn`
    uy = Math.cos(turn);
  }
  // origin = press minus the anchor carried into the view (x along right = (uy, -ux), y along up = (ux, uy))
  const ox = press[0] - r * (anchor[0] * uy + anchor[1] * ux);
  const oy = press[1] - r * (-anchor[0] * ux + anchor[1] * uy);
  return [
    [ox, oy],
    [ox + r * ux, oy + r * uy],
  ];
}
