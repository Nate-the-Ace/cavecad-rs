// A scan placed in a Profile, stood up in the cave: the Profile is the run unrolled flat, so the picture is folded back along
// the run, one upright strip per leg, exactly as the lines traced on it are (`profile_sketches_3d` in cave-scene): `s` along the
// leg's direction on the ground, `z` up.
import type { Grid } from './scan-warp';

/** A station of the run: where it is on the band, and in the cave. */
export interface RunPoint {
  s: number;
  z: number;
  at: [number, number, number];
}
interface Strip {
  from: number;
  to: number;
  start: RunPoint;
  /** The way the strip runs on the ground (unit). */
  dir: [number, number];
}

/** One strip per leg that goes anywhere on the ground; the first and last go on past the ends of the run. A leg straight up or
 *  down has no direction of its own and no width on the band; a run of nothing else stands facing the same way its lines do. */
function stripsOf(path: RunPoint[]): Strip[] {
  const out: Strip[] = [];
  for (let i = 1; i < path.length; i++) {
    const a = path[i - 1];
    const b = path[i];
    const [x, y] = [b.at[0] - a.at[0], b.at[1] - a.at[1]];
    const len = Math.hypot(x, y);
    if (len < 1e-6 || b.s - a.s < 1e-6) continue;
    out.push({ from: a.s, to: b.s, start: a, dir: [x / len, y / len] });
  }
  if (!out.length && path.length) out.push({ from: 0, to: 0, start: path[0], dir: [0, 1] });
  if (out.length) {
    out[0].from = -Infinity;
    out[out.length - 1].to = Infinity;
  }
  return out;
}

type Corner = [s: number, z: number, px: number, py: number];

/** The part of a polygon on one side of the upright line at `s` (`keep` 1: past it, -1: before it). */
function cut(poly: Corner[], s: number, keep: 1 | -1): Corner[] {
  if (!Number.isFinite(s)) return poly;
  const out: Corner[] = [];
  poly.forEach((a, i) => {
    const b = poly[(i + 1) % poly.length];
    const da = (a[0] - s) * keep;
    const db = (b[0] - s) * keep;
    if (da >= 0) out.push(a);
    if ((da > 0 && db < 0) || (da < 0 && db > 0)) {
      const t = da / (da - db);
      out.push(a.map((v, k) => v + (b[k] - v) * t) as Corner);
    }
  });
  return out;
}

/** The picture as triangles in the cave: `pos` three numbers a corner, `px` the scan pixel there. `grid` is the picture on the
 *  band (metres along the run and up); it is cut at every bend, so it touches the run's stations and never cuts a corner. */
export function standUp(grid: Grid, path: RunPoint[]): { pos: number[]; px: number[] } {
  const strips = stripsOf(path);
  const pos: number[] = [];
  const px: number[] = [];
  const corner = (i: number): Corner => [grid.dst[i][0], grid.dst[i][1], grid.src[i][0], grid.src[i][1]];
  const put = (st: Strip, [s, z, x, y]: Corner) => {
    const d = s - st.start.s;
    pos.push(st.start.at[0] + st.dir[0] * d, st.start.at[1] + st.dir[1] * d, st.start.at[2] + (z - st.start.z));
    px.push(x, y);
  };
  for (let j = 0; j < grid.rows; j++) {
    for (let i = 0; i < grid.cols; i++) {
      const a = j * (grid.cols + 1) + i;
      const c = a + grid.cols + 1;
      for (const tri of [[a, a + 1, c], [a + 1, c + 1, c]]) {
        for (const st of strips) {
          const part = cut(cut(tri.map(corner), st.from, 1), st.to, -1);
          for (let k = 2; k < part.length; k++) for (const p of [part[0], part[k - 1], part[k]]) put(st, p);
        }
      }
    }
  }
  return { pos, px };
}
