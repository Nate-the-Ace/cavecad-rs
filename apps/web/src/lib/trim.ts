// The Trim tool's geometry: a tap on a line removes the piece of it under the tap, out to the nearest place where it
// crosses another line (or itself) on each side; with no crossing on a side, out to that end of the line. Pure
// numbers, no engine and no canvas, like the eraser (lib/erase.ts), and it answers in the eraser's own terms, so the
// caller applies it the same way: one undoable edit in the view it was made in.
//
// What cuts: every other drawn line and area outline in the view (symbols and texts do not), and the line itself
// where it crosses itself. What can be trimmed: lines, not areas, symbols or texts. Lines are their stored points
// joined straight, as the eraser treats them.

import { isFillKind } from './fills.ts';
import { isStampKind } from './symbols.ts';
import type { EraseLine, EraseResult, Pt } from './erase.ts';

/** A polyline's points with the arc length at each one. */
function lengths(pts: Pt[]): number[] {
  const s = [0];
  for (let i = 1; i < pts.length; i++) s.push(s[i - 1] + Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]));
  return s;
}

/** Where segment a-b meets segment c-d, as the fraction along a-b, or null (parallel segments never cross here). */
function crossAt(a: Pt, b: Pt, c: Pt, d: Pt): number | null {
  const rx = b[0] - a[0];
  const ry = b[1] - a[1];
  const sx = d[0] - c[0];
  const sy = d[1] - c[1];
  const den = rx * sy - ry * sx;
  if (Math.abs(den) < 1e-12) return null;
  const qx = c[0] - a[0];
  const qy = c[1] - a[1];
  const t = (qx * sy - qy * sx) / den;
  const u = (qx * ry - qy * rx) / den;
  const e = 1e-9;
  return t >= -e && t <= 1 + e && u >= -e && u <= 1 + e ? Math.min(1, Math.max(0, t)) : null;
}

/** The nearest point of a polyline to p: its distance and arc length along the polyline. */
function project(p: Pt, pts: Pt[], s: number[]): { d: number; at: number } {
  let best = { d: Infinity, at: 0 };
  if (pts.length === 1) return { d: Math.hypot(p[0] - pts[0][0], p[1] - pts[0][1]), at: 0 };
  for (let i = 0; i + 1 < pts.length; i++) {
    const a = pts[i];
    const b = pts[i + 1];
    const dx = b[0] - a[0];
    const dy = b[1] - a[1];
    const l2 = dx * dx + dy * dy;
    const t = l2 === 0 ? 0 : Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2));
    const d = Math.hypot(p[0] - (a[0] + t * dx), p[1] - (a[1] + t * dy));
    if (d < best.d) best = { d, at: s[i] + t * (s[i + 1] - s[i]) };
  }
  return best;
}

/** The piece of a polyline (with optional widths) from arc length `from` to `to` (from < to). */
function piece(pts: Pt[], ws: number[] | null, s: number[], from: number, to: number): { pts: Pt[]; ws: number[] | null } {
  const at = (x: number): { p: Pt; w: number } => {
    let i = 0;
    while (i + 2 < s.length && s[i + 1] < x) i++;
    const span = s[i + 1] - s[i];
    const t = span > 0 ? Math.min(1, Math.max(0, (x - s[i]) / span)) : 0;
    const p: Pt = [pts[i][0] + (pts[i + 1][0] - pts[i][0]) * t, pts[i][1] + (pts[i + 1][1] - pts[i][1]) * t];
    return { p, w: ws ? ws[i] + (ws[i + 1] - ws[i]) * t : 0 };
  };
  const a = at(from);
  const out: Pt[] = [a.p];
  const ow: number[] = [a.w];
  for (let i = 0; i < pts.length; i++) {
    if (s[i] > from && s[i] < to) {
      out.push(pts[i]);
      ow.push(ws ? ws[i] : 0);
    }
  }
  const b = at(to);
  out.push(b.p);
  ow.push(b.w);
  return { pts: out, ws: ws ? ow : null };
}

/** Can the Trim tool cut this kind? Lines only: areas, symbols and texts go whole with the Eraser instead. */
export function trimmable(kind: string): boolean {
  return !isFillKind(kind) && !isStampKind(kind);
}

/**
 * What a tap at `p` trims from `lines` (the view's lines, in its metres): the line within `reach` of the tap (the
 * nearest one) loses the piece between the nearest crossings on each side of the tap. A line with nothing crossing it
 * goes whole; a closed line crossed fewer than twice goes whole too. An empty result when nothing is in reach.
 */
export function trimAt(lines: EraseLine[], p: Pt, reach: number): EraseResult {
  const out: EraseResult = { remove: [], edits: [], adds: [] };
  let target: EraseLine | null = null;
  let tapAt = 0;
  let bestD = reach;
  for (const l of lines) {
    if (!trimmable(l.kind) || l.points.length < 2 || l.locked) continue; // a locked line is never cut (it may still be an edge)
    const ring = l.closed && l.points.length > 2 ? [...l.points, l.points[0]] : l.points;
    const pr = project(p, ring, lengths(ring));
    if (pr.d <= bestD) {
      bestD = pr.d;
      target = l;
      tapAt = pr.at;
    }
  }
  if (!target) return out;

  const closed = !!target.closed && target.points.length > 2;
  const pts: Pt[] = closed ? [...target.points, target.points[0]] : target.points;
  const hasW = !!target.widths && target.widths.length === target.points.length;
  const ws: number[] | null = hasW ? (closed ? [...target.widths!, target.widths![0]] : target.widths!) : null;
  const s = lengths(pts);
  const total = s[s.length - 1];

  // Every place along the target where something crosses it (arc lengths).
  const hits: number[] = [];
  /** How near the target another line's end must be to count as touching it: a tenth of the tap's reach. */
  const touch = reach / 10;
  for (const l of lines) {
    if (l.points.length < 2 || isStampKind(l.kind)) continue;
    const self = l === target;
    const other = (l.closed || isFillKind(l.kind)) && l.points.length > 2 ? [...l.points, l.points[0]] : l.points;
    for (let i = 0; i + 1 < pts.length; i++) {
      for (let k = 0; k + 1 < other.length; k++) {
        // the line against itself: neighbouring segments share a point, which is not a crossing
        if (self) {
          const n = pts.length - 1;
          if (Math.abs(i - k) <= 1 || (closed && Math.abs(i - k) === n - 1)) continue;
        }
        const t = crossAt(pts[i], pts[i + 1], other[k], other[k + 1]);
        if (t !== null) hits.push(s[i] + t * (s[i + 1] - s[i]));
      }
    }
    // An open line that ends ON the target (a T, as a line trimmed back to it leaves) meets it there too. Saved, that
    // end sits a hair off the target, either side, so a crossing test alone would miss it: an end within `touch` counts.
    const ends = self || l.closed || isFillKind(l.kind) ? [] : [l.points[0], l.points[l.points.length - 1]];
    for (const e of ends) {
      for (let i = 0; i + 1 < pts.length; i++) {
        const pr = project(e, [pts[i], pts[i + 1]], [s[i], s[i + 1]]);
        if (pr.d <= touch) hits.push(pr.at);
      }
    }
  }
  const eps = Math.max(total * 1e-9, 1e-9);
  // a crossing at the very end of an open line cuts nothing off
  const cuts = [...new Set(hits.map((h) => Math.round(h / eps) * eps))].filter((h) => closed || (h > eps && h < total - eps)).sort((a, b) => a - b);

  if (!closed) {
    const before = cuts.filter((h) => h < tapAt).pop() ?? 0;
    const after = cuts.find((h) => h > tapAt) ?? total;
    const kept = [before > eps ? piece(pts, ws, s, 0, before) : null, after < total - eps ? piece(pts, ws, s, after, total) : null].filter((r): r is { pts: Pt[]; ws: number[] | null } => !!r);
    if (kept.length === 0) {
      out.remove.push(target.id);
      return out;
    }
    const len = (r: { pts: Pt[] }) => lengths(r.pts).pop() ?? 0;
    kept.sort((a, b) => len(b) - len(a)); // the longer piece keeps the line's id, as the eraser does
    out.edits.push({ id: target.id, points: kept[0].pts, widths: kept[0].ws });
    if (kept[1]) out.adds.push({ from: target.id, points: kept[1].pts, widths: kept[1].ws });
    return out;
  }

  // A closed line: the piece between the crossings either side of the tap goes; what is left is one open line.
  const ring = [...new Set(cuts.map((h) => (h >= total - eps ? 0 : h)))].sort((a, b) => a - b);
  if (ring.length < 2) {
    out.remove.push(target.id);
    return out;
  }
  const before = ring.filter((h) => h < tapAt).pop() ?? ring[ring.length - 1];
  const after = ring.find((h) => h > tapAt) ?? ring[0];
  // walk from `after` round to `before` (through the start point when it wraps)
  const keep = after < before ? piece(pts, ws, s, after, before) : joinRound(pts, ws, s, after, before, total);
  out.edits.push({ id: target.id, points: keep.pts, widths: keep.ws });
  return out;
}

/** The piece of a closed ring (given open, its first point repeated at the end) from `from` round through the start to `to`. */
function joinRound(pts: Pt[], ws: number[] | null, s: number[], from: number, to: number, total: number) {
  const a = piece(pts, ws, s, from, total);
  if (to <= 0) return a;
  const b = piece(pts, ws, s, 0, to);
  return { pts: [...a.pts, ...b.pts.slice(1)], ws: a.ws && b.ws ? [...a.ws, ...b.ws.slice(1)] : null };
}
