// The arithmetic of the cave's picture growing into the drawing (lib/flight.ts), apart from the page so
// tests/flight.check.ts can run it.

/** A turn, a scale and a move: x' = a*x - b*y + e, y' = b*x + a*y + f. */
export interface Place {
  a: number;
  b: number;
  e: number;
  f: number;
}
export type Pt2 = [number, number];
export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** The place that puts `p` on `P` and `q` on `Q`; null when either pair is one point. */
export function placeOf(p: Pt2, q: Pt2, P: Pt2, Q: Pt2): Place | null {
  const dx = q[0] - p[0], dy = q[1] - p[1], DX = Q[0] - P[0], DY = Q[1] - P[1];
  const d = dx * dx + dy * dy;
  if (!(d > 1e-9) || !(DX * DX + DY * DY > 1e-9)) return null;
  const a = (dx * DX + dy * DY) / d, b = (dx * DY - dy * DX) / d;
  return { a, b, e: P[0] - a * p[0] + b * p[1], f: P[1] - b * p[0] - a * p[1] };
}

export const put = (m: Place, p: Pt2): Pt2 => [m.a * p[0] - m.b * p[1] + m.e, m.b * p[0] + m.a * p[1] + m.f];

/** `outer` after `inner`. */
export const after = (outer: Place, inner: Place): Place => {
  const [e, f] = put(outer, [inner.e, inner.f]);
  return { a: outer.a * inner.a - outer.b * inner.b, b: outer.b * inner.a + outer.a * inner.b, e, f };
};

export function undone(m: Place): Place {
  const d = m.a * m.a + m.b * m.b;
  const a = m.a / d, b = -m.b / d;
  return { a, b, e: -(a * m.e - b * m.f), f: -(b * m.e + a * m.f) };
}

/** A picture's view box shown whole in the middle of a box on the page. */
export function fitted(view: [number, number, number, number], box: Box): Place {
  const k = Math.min(box.width / view[2], box.height / view[3]);
  return { a: k, b: 0, e: box.left + box.width / 2 - k * (view[0] + view[2] / 2), f: box.top + box.height / 2 - k * (view[1] + view[3] / 2) };
}

/** How big `m` draws things. */
export const sizeOf = (m: Place) => Math.hypot(m.a, m.b);
