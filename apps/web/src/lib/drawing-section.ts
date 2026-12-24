// A stretch of passage worth drawing a wall along: the tutorial glides the Map in to it after Wall is picked.
// Engine-free (only the scene's numbers), so it is checked in tests/tour.check.ts. Run: npm run test:tour

type Pt = [number, number, number];

/** What this needs of the Map's scene (`Scene` in lib/engine.ts). */
export interface SectionScene {
  stations: { at: Pt }[];
  legs: { from: Pt; to: Pt; style: string }[];
  lrud?: { from: Pt; to: Pt }[];
  bounds?: number[] | null;
}

/** A box to frame: [x0, y0, z0, x1, y1, z1] in scene metres. */
export type Box = [number, number, number, number, number, number];

const key = (p: Pt) => `${Math.round(p[0] * 1000)},${Math.round(p[1] * 1000)},${Math.round(p[2] * 1000)}`;
const plan = (a: Pt, b: Pt) => Math.hypot(b[0] - a[0], b[1] - a[1]);
/** A leg that reads as passage in the Top view: long enough on plan and more level than steep (a pitch is a dot from above). */
const flat = (a: Pt, b: Pt) => {
  const h = plan(a, b);
  return h > 0.5 && h >= 0.6 * Math.hypot(h, b[2] - a[2]);
};

/**
 * The stretch to draw along: up to `legs` level legs in a row through stations that are not junctions, the longest
 * on plan near the middle of the cave, as a box around their stations and their LRUD walls with some margin.
 * Chosen the same way every time. A cave with no level leg gets the station nearest its middle and a few metres
 * around it; null only for a cave with no stations.
 */
export function drawingSection(s: SectionScene, legs = 3): Box | null {
  if (!s.stations.length) return null;
  const pts = s.stations.map((st) => st.at);
  const b = s.bounds && s.bounds.length >= 6 ? s.bounds : boxOf(pts);
  const mid: Pt = [(b[0] + b[3]) / 2, (b[1] + b[4]) / 2, (b[2] + b[5]) / 2];
  const caveR = Math.max(1, Math.hypot(b[3] - b[0], b[4] - b[1]) / 2);

  // how many legs (of any kind) meet at each point: a chain runs on only through points where exactly two meet
  const deg = new Map<string, number>();
  for (const l of s.legs) for (const p of [l.from, l.to]) deg.set(key(p), (deg.get(key(p)) ?? 0) + 1);
  const at = new Map<string, number[]>();
  const ok = s.legs.map((l) => l.style !== 'tie' && l.style !== 'closure' && flat(l.from, l.to));
  s.legs.forEach((l, i) => {
    if (!ok[i]) return;
    for (const p of [l.from, l.to]) at.set(key(p), [...(at.get(key(p)) ?? []), i]);
  });

  // chains of level legs, each as its points in order
  const used = new Set<number>();
  const chains: Pt[][] = [];
  s.legs.forEach((l, i) => {
    if (!ok[i] || used.has(i)) return;
    used.add(i);
    const chain: Pt[] = [l.from, l.to];
    const grow = (end: () => Pt, put: (p: Pt) => void) => {
      for (;;) {
        const p = end();
        if (deg.get(key(p)) !== 2) return;
        const next = (at.get(key(p)) ?? []).find((j) => !used.has(j));
        if (next === undefined) return;
        used.add(next);
        const n = s.legs[next];
        put(key(n.from) === key(p) ? n.to : n.from);
      }
    };
    grow(() => chain[chain.length - 1], (p) => chain.push(p));
    grow(() => chain[0], (p) => chain.unshift(p));
    chains.push(chain);
  });

  let best: Pt[] | null = null;
  let bestScore = -Infinity;
  for (const c of chains) {
    const k = Math.min(legs, c.length - 1);
    for (let i = 0; i + k < c.length; i++) {
      const w = c.slice(i, i + k + 1);
      let len = 0;
      for (let j = 1; j < w.length; j++) len += plan(w[j - 1], w[j]);
      const cx = w.reduce((a, p) => a + p[0], 0) / w.length;
      const cy = w.reduce((a, p) => a + p[1], 0) / w.length;
      const away = Math.min(1, Math.hypot(cx - mid[0], cy - mid[1]) / caveR);
      const score = len * (1 - 0.6 * away);
      if (score > bestScore + 1e-9) {
        bestScore = score;
        best = w;
      }
    }
  }

  if (!best) {
    // no level passage (a shaft): the station nearest the middle, with room around it
    let near = pts[0];
    for (const p of pts) if (plan(p, mid) < plan(near, mid)) near = p;
    const r = Math.max(2, caveR * 0.25);
    return [near[0] - r, near[1] - r, near[2], near[0] + r, near[1] + r, near[2]];
  }

  // the stations' walls (LRUD) belong in the picture too
  const keys = new Set(best.map(key));
  const all = [...best];
  for (const w of s.lrud ?? []) if (keys.has(key(w.from))) all.push(w.to);
  const box = boxOf(all);
  const pad = Math.max(1, 0.15 * Math.max(box[3] - box[0], box[4] - box[1]));
  return [box[0] - pad, box[1] - pad, box[2], box[3] + pad, box[4] + pad, box[5]];
}

function boxOf(pts: Pt[]): Box {
  const b: Box = [Infinity, Infinity, Infinity, -Infinity, -Infinity, -Infinity];
  for (const p of pts) {
    for (let i = 0; i < 3; i++) {
      b[i] = Math.min(b[i], p[i]);
      b[i + 3] = Math.max(b[i + 3], p[i]);
    }
  }
  return b;
}
