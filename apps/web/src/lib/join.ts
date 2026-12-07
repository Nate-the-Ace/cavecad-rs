// Join: makes one line of lines that meet end to end. Pure numbers, no engine and no canvas, like the eraser
// (lib/erase.ts) and Trim (lib/trim.ts), and it answers in the eraser's own terms: the line that is kept gets all the
// points (an edit), the lines joined onto it go (removes), so the engine applies it as one undoable edit.
//
// What joins: open lines that share an end vertex (an end of one lies on an end of the other, within `tolerance`).
// Not areas, symbols, texts or notes with leaders, and not a line that is already a closed loop. A line joined the
// other way round is turned, so the result always runs on from the kept line's end. The kept line is the first one
// given (the one picked first): the joined line has its id, its type, its style and its note; the others' are gone.
// Several lines that meet in a chain become one line; a chain whose last end meets its first becomes a closed loop.
// Where three or more ends meet at one vertex, the lines given first are the two that join there.

import { isFillKind } from './fills.ts';
import { isStampKind } from './symbols.ts';
import type { EraseLine, EraseResult, Pt } from './erase.ts';

/** How near two ends must lie to be the same vertex, in the view's metres: a snapped end lands exactly, this allows for arithmetic. */
export const JOIN_TOLERANCE = 0.01;

/** One line made by a join. */
export interface Joined {
  /** The line that is kept (it now has every point). */
  keep: string;
  /** The lines joined onto it, in the order they were joined (they are removed). */
  joined: string[];
  /** True when the chain came back to its own start: the kept line is to be closed into a loop. */
  closes: boolean;
}

/** What a join does: the plan for the engine, and what each kept line took in. */
export interface JoinResult {
  plan: EraseResult;
  made: Joined[];
}

/** True for a line Join can work on: an open line of two or more points that is not an area, a symbol, a text or a note. */
export function joinable(line: EraseLine): boolean {
  return !line.closed && line.points.length >= 2 && !isFillKind(line.kind) && !isStampKind(line.kind);
}

const near = (a: Pt, b: Pt, tol: number) => Math.hypot(a[0] - b[0], a[1] - b[1]) <= tol;

/**
 * Joins `lines` (all in one view, in that view's metres, in the order they were picked) wherever they share an end.
 * Lines that meet nothing are left as they are. `made` is empty when nothing can be joined.
 */
export function joinLines(lines: EraseLine[], tolerance = JOIN_TOLERANCE): JoinResult {
  const out: JoinResult = { plan: { remove: [], edits: [], adds: [] }, made: [] };
  const pool = lines.filter(joinable);
  const used = new Set<string>();

  for (const first of pool) {
    if (used.has(first.id)) continue;
    used.add(first.id);
    let pts: Pt[] = first.points.map((p) => [p[0], p[1]]);
    // pen weights are kept only if some line in the chain has them; a line without is the normal weight
    let widths: (number[] | null) = first.widths ? [...first.widths] : null;
    const weightsOf = (l: EraseLine, n: number) => (l.widths && l.widths.length === n ? [...l.widths] : new Array<number>(n).fill(1));
    const joined: string[] = [];
    let closes = false;

    for (;;) {
      // the chain's own two ends met: it is a loop now, and nothing more can join it
      if (joined.length && pts.length >= 4 && near(pts[0], pts[pts.length - 1], tolerance)) {
        pts.pop();
        widths?.pop();
        closes = true;
        break;
      }
      const tail = pts[pts.length - 1];
      const head = pts[0];
      let grew = false;
      for (const next of pool) {
        if (used.has(next.id)) continue;
        const a = next.points[0];
        const b = next.points[next.points.length - 1];
        // onto the kept line's end first, so it runs on the way it was drawn; else onto its start
        const at: 'tail' | 'head' | null = near(tail, a, tolerance) || near(tail, b, tolerance) ? 'tail' : near(head, a, tolerance) || near(head, b, tolerance) ? 'head' : null;
        if (!at) continue;
        let add: Pt[] = next.points.map((p) => [p[0], p[1]]);
        let addW = weightsOf(next, add.length);
        const flip = at === 'tail' ? !near(tail, a, tolerance) : !near(head, b, tolerance);
        if (flip) {
          add = add.reverse();
          addW = addW.reverse();
        }
        if (next.widths && !widths) widths = new Array<number>(pts.length).fill(1);
        if (at === 'tail') {
          // the shared vertex is kept once, where the kept line has it
          pts = [...pts, ...add.slice(1)];
          if (widths) widths = [...widths, ...addW.slice(1)];
        } else {
          pts = [...add.slice(0, -1), ...pts];
          if (widths) widths = [...addW.slice(0, -1), ...widths];
        }
        used.add(next.id);
        joined.push(next.id);
        grew = true;
        break;
      }
      if (!grew) break;
    }

    if (!joined.length) continue;
    out.plan.edits.push({ id: first.id, points: pts, widths });
    out.plan.remove.push(...joined);
    out.made.push({ keep: first.id, joined, closes });
  }
  return out;
}

/** What Join's button says: what it will do, or why it is greyed out. */
export function joinTitle(selected: number, made: Joined[]): string {
  if (made.length) {
    const lines = made.reduce((n, m) => n + m.joined.length + 1, 0);
    return `Join: make ${made.length === 1 ? 'one line' : `${made.length} lines`} of the ${lines} selected lines that meet end to end. The joined line keeps the type and style of the line picked first.`;
  }
  return selected < 2 ? 'Join: select two or more lines that meet end to end (Shift-click adds a line).' : 'Join: none of the selected lines share an end. Drag an end onto the other line\'s end first (object snap lands it exactly).';
}
