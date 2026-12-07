// The grips of a selected line, the way AutoCAD shows a polyline's: a square on every fit point (vertex) and a flat,
// wide bar on the middle of every stretch between two of them. Resting the pointer on one opens a small menu of what
// can be done there (lib/grip-menu.svelte.ts). Every view (the Map, the Profile, the Cross Section, the sketchpad)
// asks this where the grips are, which one is under the pointer, what its menu offers, and what each item does to the
// line's fit points. Pure numbers.
//
// Built to be added to, in three small registries, each open to any file:
//   - glyphs   (lib/grip-glyphs.ts): the shapes grips are drawn as;
//   - kinds    (`registerGripKind`): where a kind of grip sits on a line and which glyph it wears;
//   - actions  (`registerGripAction`): one line of a grip's menu, and what it does.
// A new grip, shape or menu item is one register call; the views and this file's functions do not change.
import { drawGlyph, glyphOf, hitsGlyph } from './grip-glyphs.ts';
import { smooth, straightFlags, straightText, type Pt } from './spline.ts';

/** One grip of the selected line, on screen. */
export interface Grip {
  /** Which kind of grip (`vertex`, `mid`, or one registered later). */
  kind: string;
  /** The glyph it is drawn as (lib/grip-glyphs.ts). */
  glyph: string;
  /** Which fit point it belongs to: the vertex itself, or for a midpoint the point its stretch starts at. */
  index: number;
  at: Pt;
  /** Which way the line runs here, in radians (a glyph lies along it). */
  angle: number;
  /** True for the first or last point of an open line. */
  end: boolean;
  /** A midpoint's stretch is straight now (not part of the smooth curve). */
  straight?: boolean;
}

/** What a kind of grip is told about the line. */
export interface GripLine {
  /** The fit points on screen. */
  screen: Pt[];
  closed: boolean;
  /** True for a symbol, a text or a note with a leader (they have only their own points). */
  stamp: boolean;
  /** Which stretches are straight (lib/spline.ts `straightFlags`), or ''. */
  straight: string;
}

/** One kind of grip: where its grips sit, and how early it is tried when two grips overlap (lower first). */
export interface GripKind {
  id: string;
  /** Lower is tried first when the pointer is on two grips at once. */
  order: number;
  place: (line: GripLine) => Grip[];
}

/** A line's fit points and pen weights. Points may carry more than x and y (the Map's have a height). */
export interface Fit<P extends number[]> {
  points: P[];
  widths: number[] | null;
  /** Which stretches are straight: one 0 or 1 per point (1: the stretch leaving that point), '' or absent for none. */
  straight?: string;
}

/** What starting an action gives: the line's new points, and which point now follows the pointer (-1: finished at once). */
export interface Started<P extends number[]> {
  fit: Fit<P>;
  follow: number;
}

/** One line of a grip's menu, and what it does. */
export interface GripAction {
  id: string;
  label: string;
  hint: string;
  /** Where it comes in the menu (lower first). */
  order: number;
  /** Whether a grip offers it (`points` is how many fit points the line has). */
  offered: (grip: Grip, points: number, closed: boolean) => boolean;
  /** Starts it. `at` is where a new point begins, in the line's own coordinates. Must not change `fit`. */
  start: <P extends number[]>(grip: Grip, fit: Fit<P>, closed: boolean, at: P) => Started<P>;
}

const kinds = new Map<string, GripKind>();
const actions = new Map<string, GripAction>();

/** Adds a kind of grip (or replaces the one of the same id). */
export function registerGripKind(kind: GripKind): GripKind {
  kinds.set(kind.id, kind);
  return kind;
}

/** Adds a menu action (or replaces the one of the same id). */
export function registerGripAction(action: GripAction): GripAction {
  actions.set(action.id, action);
  return action;
}

/** The registered action ids, in menu order. */
export const gripActionIds = (): string[] => [...actions.values()].sort((a, b) => a.order - b.order).map((a) => a.id);

const copy = <P extends number[]>(fit: Fit<P>): Fit<P> => ({ points: fit.points.map((p) => [...p] as P), widths: fit.widths ? [...fit.widths] : null, straight: fit.straight ?? '' });

/** A line's straight flags, one per point (all false when it has none, or they do not fit its points). */
const flagsOf = <P extends number[]>(fit: Fit<P>): boolean[] => {
  const f = straightFlags(fit.straight, fit.points.length);
  return f.length ? f : fit.points.map(() => false);
};

// ---- the kinds CaveCAD starts with ----

registerGripKind({
  id: 'vertex',
  order: 0,
  place: ({ screen, closed }) => {
    const n = screen.length;
    // a vertex's square stays upright (angle 0), as in other CAD programs
    return screen.map((at, index) => ({ kind: 'vertex', glyph: 'square', index, at, angle: 0, end: !closed && (index === 0 || index === n - 1) }));
  },
});

registerGripKind({
  id: 'mid',
  order: 1,
  place: ({ screen, closed, stamp, straight }) => {
    const n = screen.length;
    if (stamp || n < 2) return [];
    const per = 10;
    const curve = n < 3 ? null : smooth(screen, null, per, closed, straight).pts;
    const flat = straightFlags(straight, n);
    const spans = closed && n >= 3 ? n : n - 1;
    const room = 2 * (glyphOf('square').halfLength + glyphOf('bar').halfLength) + 6;
    const out: Grip[] = [];
    for (let i = 0; i < spans; i++) {
      const a = screen[i];
      const b = screen[(i + 1) % n];
      // a stretch too short on screen to hold a bar between its two squares gets none
      if (Math.hypot(b[0] - a[0], b[1] - a[1]) < room) continue;
      let at: Pt = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
      let before = a;
      let after = b;
      if (curve) {
        // on the curve itself, not on the chord
        at = curve[i * per + per / 2];
        before = curve[i * per + per / 2 - 1];
        after = curve[i * per + per / 2 + 1];
      }
      out.push({ kind: 'mid', glyph: 'bar', index: i, at, angle: Math.atan2(after[1] - before[1], after[0] - before[0]), end: false, straight: !!flat[i] });
    }
    return out;
  },
});

// ---- the actions CaveCAD starts with (AutoCAD's own words for a polyline's grips) ----

registerGripAction({
  id: 'stretch',
  label: 'Stretch vertex',
  hint: 'Move this vertex: it follows the pointer, click to place it',
  order: 10,
  offered: (grip) => grip.kind === 'vertex',
  start: (grip, fit) => ({ fit: copy(fit), follow: grip.index }),
});

registerGripAction({
  id: 'extend',
  label: 'Extend',
  hint: 'Carry the line on from this end: this vertex stays, a new one follows the pointer, click to place it',
  order: 20,
  offered: (grip) => grip.kind === 'vertex' && grip.end,
  start: (grip, fit, _closed, at) => {
    const { points, widths } = copy(fit);
    const flags = flagsOf(fit);
    const n = points.length;
    // the end vertex stays where it is; the new one goes beyond it, on a new curved stretch
    if (grip.index === 0) {
      points.unshift(at);
      widths?.unshift(widths[0]);
      flags.unshift(false);
      return { fit: { points, widths, straight: straightText(flags) }, follow: 0 };
    }
    points.push(at);
    widths?.push(widths[n - 1]);
    flags[n - 1] = false;
    flags.push(false);
    return { fit: { points, widths, straight: straightText(flags) }, follow: n };
  },
});

registerGripAction({
  id: 'add',
  label: 'Add vertex',
  hint: 'Put a new vertex here: it follows the pointer, click to place it',
  order: 30,
  offered: (grip) => grip.kind === 'vertex' || grip.kind === 'mid',
  start: (grip, fit, closed, at) => {
    const { points, widths } = copy(fit);
    const n = points.length;
    // on the stretch after this grip's point (the last vertex of an open line adds towards the one before)
    const after = grip.kind === 'vertex' && !closed && grip.index === n - 1 ? grip.index - 1 : grip.index;
    const insert = after + 1;
    points.splice(insert, 0, at);
    if (widths) widths.splice(insert, 0, (widths[after] + widths[(after + 1) % n]) / 2);
    // the stretch is now two: both are what it was (a straight one stays straight either side of the new vertex)
    const flags = flagsOf(fit);
    flags.splice(insert, 0, flags[after]);
    return { fit: { points, widths, straight: straightText(flags) }, follow: insert };
  },
});

registerGripAction({
  id: 'remove',
  label: 'Remove vertex',
  hint: 'Take this vertex out: the line runs on between its neighbours',
  order: 40,
  // while the line would still be a line (a loop, still a loop) without it
  offered: (grip, points, closed) => grip.kind === 'vertex' && points > (closed ? 3 : 2),
  start: (grip, fit) => {
    const { points, widths } = copy(fit);
    const flags = flagsOf(fit);
    const n = points.length;
    // the two stretches that met here become one: straight only if both were
    const before = (grip.index - 1 + n) % n;
    flags[before] = flags[before] && flags[grip.index];
    points.splice(grip.index, 1);
    widths?.splice(grip.index, 1);
    flags.splice(grip.index, 1);
    return { fit: { points, widths, straight: straightText(flags) }, follow: -1 };
  },
});

const setStraight = (to: boolean) => <P extends number[]>(grip: Grip, fit: Fit<P>): Started<P> => {
  const flags = flagsOf(fit);
  flags[grip.index] = to;
  return { fit: { ...copy(fit), straight: straightText(flags) }, follow: -1 };
};

registerGripAction({
  id: 'straighten',
  label: 'Make straight',
  hint: 'Draw this stretch as a straight line between its two vertices',
  order: 50,
  offered: (grip) => grip.kind === 'mid' && !grip.straight,
  start: setStraight(true),
});

registerGripAction({
  id: 'curve',
  label: 'Make curved',
  hint: 'Draw this stretch as part of the smooth curve again',
  order: 51,
  offered: (grip) => grip.kind === 'mid' && !!grip.straight,
  start: setStraight(false),
});

// ---- what the views call ----

/** The grips of a line whose fit points are at `screen` (pixels): every registered kind's, in the order kinds are tried. */
export function gripsOf(screen: Pt[], closed: boolean, stamp = false, straight = ''): Grip[] {
  const line: GripLine = { screen, closed, stamp, straight };
  return [...kinds.values()].sort((a, b) => a.order - b.order).flatMap((k) => k.place(line));
}

/** The grip at (`x`, `y`), or null. Kinds are tried in their order (a vertex before a midpoint); within a kind the nearest wins. */
export function gripAt(grips: Grip[], x: number, y: number, reach: number): Grip | null {
  const order = (g: Grip) => kinds.get(g.kind)?.order ?? 99;
  let best: Grip | null = null;
  let bestD = Infinity;
  for (const g of grips) {
    const pad = Math.max(0, reach - glyphOf('square').halfLength);
    if (!hitsGlyph(g.glyph, g.at, g.angle, x, y, pad)) continue;
    const d = Math.hypot(g.at[0] - x, g.at[1] - y);
    if (!best || order(g) < order(best) || (order(g) === order(best) && d < bestD)) {
      best = g;
      bestD = d;
    }
  }
  return best;
}

/** True when two grips are the same grip of the same line. */
export const sameGrip = (a: Grip | null, b: Grip | null): boolean => !!a && !!b && a.kind === b.kind && a.index === b.index;

/** Paints the grips, each as its glyph; the one under the pointer (`hot`) is filled. */
export function drawGrips(g: CanvasRenderingContext2D, grips: Grip[], color: string, bg: string, hot: Grip | null = null): void {
  for (const k of grips) drawGlyph(g, k.glyph, k.at, k.angle, { color, bg, hot: sameGrip(k, hot) });
}

/** A grip's menu: every registered action that grip offers, in menu order. */
export function gripItems(grip: Grip, points: number, closed: boolean): GripAction[] {
  return [...actions.values()].filter((a) => a.offered(grip, points, closed)).sort((a, b) => a.order - b.order);
}

/**
 * Starts a menu action: the line's new fit points, and which point now follows the pointer (-1 when the action is
 * finished at once, like Remove). `at` is where a new point starts, in the line's own coordinates. An action the grip
 * does not offer changes nothing.
 */
export function startAction<P extends number[]>(action: string, grip: Grip, fit: Fit<P>, closed: boolean, at: P): Started<P> {
  const a = actions.get(action);
  if (!a || !a.offered(grip, fit.points.length, closed)) return { fit: copy(fit), follow: -1 };
  return a.start(grip, fit, closed, at);
}
