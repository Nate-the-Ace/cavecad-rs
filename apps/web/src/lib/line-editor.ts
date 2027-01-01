// Editing drawn linework on a 2D canvas: select a line, pick up one of its fit points and move it,
// double-click to add a fit point, Delete to remove the line. One implementation for every view
// that draws on a canvas (Profile, Cross Section). The view says where its lines are and how
// world and screen relate; this decides what a press, a drag and a key do.
import { distanceToCurve, distanceToPolyline, insertionAt, insideCurve, nearestPoint, refit, type Pt } from './spline.ts';
import { isFillKind } from './fills.ts';
import { hitsLabelNote, hitsStamp, isStampKind, leaderLook, stampEditSpot, withLabelSpots } from './symbols.ts';
import { arrowAt, attachOf, nearestVertex, resolveLeaders, withArrow, withoutArrow } from './leader-edit.ts';
import { withAttach } from './line-style-text.ts';
import { gripAt, gripItems, gripsOf, startAction, type Grip, type GripAction } from './grips.ts';
import { setPlacement } from './placing.ts';
import { straightFlags, straightText } from './spline.ts';

/** How near, in pixels, a point is to a line (a symbol counts as its whole body). */
function reach(l: { points: Pt[]; closed?: boolean; kind?: string; text?: string; style?: string; straight?: string }, toScreen: (p: Pt) => Pt, x: number, y: number, paperPx?: number, ornament?: OrnamentOf): number {
  if (isStampKind(l.kind) && l.points.length >= 2) return hitsStamp(l.kind ?? '', l.text, toScreen(l.points[0]), toScreen(l.points[1]), x, y, 4, leaderLook(l.style, paperPx), l.points.slice(2).map(toScreen)) ? 0 : Infinity;
  let d = distanceToCurve(l.points.map(toScreen), x, y, !!l.closed, l.straight);
  // a shaped line (ledge ticks, pit hachures, flowstone, slope, ...) is picked by any part of its marks, not only by the line itself
  if (ornament && d > 2) for (const line of ornament(l) ?? []) d = Math.min(d, distanceToPolyline(line.map(toScreen), x, y));
  return d;
}

/** The marks that dress a shaped line, as polylines in the view's own coordinates (none for a plain line). */
export type OrnamentOf = (l: { points: Pt[]; closed?: boolean; kind?: string; id?: string }) => Pt[][];

/**
 * The topmost line at a point: a line, symbol or area's edge within reach first (topmost wins), then any area the point is
 * inside, so the hatch of a fill can be clicked as well as its outline, while a click on a wall or symbol that lies over a
 * fill still gets the wall or symbol. Returns the index, or -1.
 */
export function topLineAt<T extends { points: Pt[]; closed?: boolean; kind?: string; text?: string; style?: string; straight?: string }>(lines: T[], toScreen: (p: Pt) => Pt, x: number, y: number, reachPx: number, paperPx?: number, ornament?: OrnamentOf): number {
  return linesAt(lines, toScreen, x, y, reachPx, paperPx, ornament)[0] ?? -1;
}

/**
 * Every line at a point, topmost first (the stack selection cycling lists): lines, symbols and area edges within reach in
 * drawing order from the top, then the areas the point is inside. The first is what `topLineAt` picks. Indices into `lines`.
 */
export function linesAt<T extends { points: Pt[]; closed?: boolean; kind?: string; text?: string; style?: string; straight?: string }>(lines: T[], toScreen: (p: Pt) => Pt, x: number, y: number, reachPx: number, paperPx?: number, ornament?: OrnamentOf): number[] {
  const out: number[] = [];
  const locked = (i: number) => isLocked(lines[i]); // a locked layer or trip is never picked
  for (let i = lines.length - 1; i >= 0; i--) if (!locked(i) && reach(lines[i], toScreen, x, y, paperPx, ornament) <= reachPx) out.push(i);
  for (let i = lines.length - 1; i >= 0; i--) if (!out.includes(i) && !locked(i) && isFillKind(lines[i].kind) && lines[i].points.length >= 3 && insideCurve(lines[i].points.map(toScreen), x, y, lines[i].straight)) out.push(i);
  return out;
}

export interface EditableLine {
  id: string;
  points: Pt[];
  widths: number[] | null;
  /** True when the curve loops back from the last point to the first. */
  closed?: boolean;
  /** What it is (wall, ledge, ...). */
  kind?: string;
  /** Words that go with it. */
  text?: string;
  /** How this one line differs from its type's look (and a leader's arrow, line, frame and size). */
  style?: string;
  /** Which stretches are straight instead of curved: one 0 or 1 per point (1: the stretch leaving that point), or none. */
  straight?: string;
}

/** True for a line on a locked layer or trip (the scene marks it `locked`): drawn, never picked, erased or carried on. */
export const isLocked = (l: object): boolean => !!(l as { locked?: boolean }).locked;

/** True for a line that goes on past the end of the profile on screen: only a piece of it is drawn here, so it can be picked but not reshaped, cut or carried on. */
export const isPiece = (l: object): boolean => !!(l as { clipped?: boolean }).clipped;

export interface Hooks<T extends EditableLine> {
  /** The lines drawn in this view, in drawing order. */
  lines: () => T[];
  toScreen: (p: Pt) => Pt;
  toWorld: (x: number, y: number) => Pt;
  /** The selected line's id (shared across views), and a way to change it. */
  selected: () => string;
  select: (id: string, additive?: boolean) => void;
  /** On a touch screen every press adds to the selection (or takes the line out) and only a press on nothing clears it; true then. */
  append?: () => boolean;
  /** Every selected line, when more than one can be (`selected` then gives a line only while it is the only one). */
  ids?: () => string[];
  /** Saves new fit points for a line and, when `straight` is given, which of its stretches are straight (one undoable edit). */
  commit: (id: string, points: Pt[], widths: number[] | null, straight?: string) => void;
  /** Saves which stretches of a line are straight, its points as they are (one undoable edit). A view without it offers no Make straight. */
  setStraight?: (id: string, straight: string) => void;
  /** Deletes a line (one undoable edit). */
  remove: (id: string) => void;
  redraw: () => void;
  /** How many pixels a millimetre of paper is here (a leader's text is sized on paper), when the view knows. */
  paperPx?: () => number;
  /** The marks that dress a shaped line, so it can be picked by any part of them. */
  ornament?: OrnamentOf;
  /** A leader waiting for its next press to add or remove an arrow (`''` for none); `arrowDone` says it was used. */
  arrowOp?: (id: string) => '' | 'add' | 'remove';
  arrowDone?: () => void;
  /** Saves a leader's moved points together with its style (where its arrows are fastened) as one undoable edit. */
  commitLeader?: (id: string, points: Pt[], style: string) => void;
  /**
   * Object snap for a point being placed or moved (a fit point, a leader tip) at screen (`x`, `y`): the snapped point, or null
   * when nothing is in reach or snapping is off. When a view gives this, it replaces the old nearest-vertex fastening.
   */
  snap?: (x: number, y: number, exclude: string) => Pt | null;
}

/** How close, in pixels, a press must be to a line to select it, and to a fit point to pick it up. */
const FINE_LINE_REACH = 7;
const FINE_HANDLE_REACH = 10;
/** How far, in pixels, a press on a midpoint bar must move before it adds a vertex (less is a click, which adds nothing). */
const BAR_DRAG_PX = 4;
/** How close, in pixels, a dragged arrow tip must come to another thing's point to fasten to it. */
const FINE_SNAP_REACH = 10;

/** A finger is blunter than a mouse: on a touch screen (a coarse primary pointer) every reach is this many times larger. */
export const FINGER_FACTOR = 2.4;
const coarse = (): boolean => typeof matchMedia === 'function' && matchMedia('(pointer: coarse)').matches;
const scaled = (px: number): number => (coarse() ? Math.round(px * FINGER_FACTOR) : px);
const lineReach = (): number => scaled(FINE_LINE_REACH);
const handleReach = (): number => scaled(FINE_HANDLE_REACH);
const snapReach = (): number => scaled(FINE_SNAP_REACH);

export class LineEditor<T extends EditableLine = EditableLine> {
  /** A fit point being moved: the line, which point, and the line's points as they are right now. */
  private drag: { id: string; index: number; points: Pt[]; widths: number[] | null; stamp: boolean; leader: boolean; placing?: boolean; straight?: string; bar?: { x: number; y: number } } | null = null;
  /** The grip of the selected line the pointer is on (drawn filled), or null. */
  hot: Grip | null = null;

  private readonly h: Hooks<T>;
  /** The lines under the last plain press that selected, topmost first (what selection cycling offers). */
  private pressed: string[] = [];

  constructor(hooks: Hooks<T>) {
    this.h = hooks;
  }

  /** True while a fit point is being moved. */
  get dragging(): boolean {
    return this.drag !== null;
  }

  /** The id of the line whose fit point is being moved, or ''. */
  get dragId(): string {
    return this.drag?.id ?? '';
  }

  /** A point to fasten a leader tip to: object snap when the view gives it, else the nearest vertex of another thing. */
  private snapped(x: number, y: number, exclude: string): Pt | null {
    if (this.h.snap) return this.h.snap(x, y, exclude);
    return nearestVertex(this.shown(), exclude, this.h.toScreen, x, y, snapReach());
  }

  /** The lines drawn here (every labelled symbol with its label's note point); a hidden layer's never reach the view. */
  private shown(): T[] {
    return resolveLeaders(withLabelSpots(this.h.lines()));
  }

  /** The lines to draw: the one being dragged shows its live points. */
  display(): T[] {
    const d = this.drag;
    return this.shown().map((l) => (d && l.id === d.id ? { ...l, points: d.points, widths: d.widths, straight: d.straight !== undefined ? d.straight : l.straight } : l));
  }

  /** Screen positions of the selected line's fit points (empty when nothing is selected here). */
  handles(): Pt[] {
    const l = this.selectedLine();
    return l ? l.points.map(this.h.toScreen) : [];
  }

  /** The selected line's grips on screen (lib/grips.ts): a square on each fit point and a bar on each stretch between. None while several lines are selected. */
  grips(): Grip[] {
    if ((this.h.ids?.().length ?? 1) > 1) return [];
    const l = this.selectedLine();
    return l ? gripsOf(l.points.map(this.h.toScreen), !!l.closed, isStampKind(l.kind), l.straight) : [];
  }

  /** True while a point placed from a grip's menu is following the pointer, waiting for the click that puts it down. */
  get placing(): boolean {
    return !!this.drag?.placing;
  }

  /**
   * The pointer rests at screen (`x`, `y`) with nothing pressed: the grip there and its menu, or null. Also remembers
   * the grip so it is drawn filled. A symbol, a text or a note has no menu (its points are its own handles).
   */
  hover(x: number, y: number): { grip: Grip; key: string; items: GripAction[] } | null {
    // nothing selected (the usual case as the pointer moves): no list of lines is built at all
    const l = this.drag || !this.h.selected() ? undefined : this.selectedLine();
    const grip = l && !isStampKind(l.kind) ? gripAt(this.grips(), x, y, handleReach()) : null;
    const changed = (grip?.kind ?? '') !== (this.hot?.kind ?? '') || (grip?.index ?? -1) !== (this.hot?.index ?? -1);
    this.hot = grip;
    if (changed) this.h.redraw();
    return grip && l ? { grip, key: `${l.id}:${grip.kind}:${grip.index}`, items: gripItems(grip, l.points.length, !!l.closed).filter((i) => this.h.setStraight || (i.id !== 'straighten' && i.id !== 'curve')) } : null;
  }

  /**
   * Does what a grip's menu item says, with the pointer at screen (`x`, `y`). Remove is saved at once; the others
   * leave a point following the pointer until the next press puts it down (Escape drops it, saving nothing).
   */
  act(action: string, grip: Grip, x: number, y: number): void {
    const l = this.selectedLine();
    if (!l || isStampKind(l.kind)) return;
    const r = startAction(action, grip, { points: l.points, widths: l.widths, straight: l.straight }, !!l.closed, this.h.toWorld(x, y));
    this.hot = null;
    const straight = this.h.setStraight ? (r.fit.straight ?? '') : undefined;
    if (r.follow < 0) {
      // done at once: only the flags changed (Make straight, Make curved), or a vertex went (Remove)
      if (r.fit.points.length === l.points.length) straight !== undefined && this.h.setStraight?.(l.id, straight);
      else this.h.commit(l.id, r.fit.points, r.fit.widths, straight);
    } else {
      this.drag = { id: l.id, index: r.follow, points: r.fit.points, widths: r.fit.widths, stamp: false, leader: false, placing: true, straight };
      setPlacement(() => this.cancel()); // Escape drops it from anywhere (lib/placing.ts)
    }
    this.h.redraw();
  }

  private selectedLine(): T | undefined {
    const l = this.display().find((k) => k.id === this.h.selected());
    return l && !isPiece(l) ? l : undefined;
  }

  /** The selection change a plain press is waiting to make until the finger lifts without having moved (a tap, not a pan). */
  private tapPending: { id: string; x: number; y: number } | null = null;
  /** Where a press picked up a handle: on a touch screen, letting go there without a drag takes the line out of the selection. */
  private dragFrom: { id: string; x: number; y: number } | null = null;

  /** Lifts the finger at (`x`, `y`): makes the selection change that press waited for, if it was a tap. Returns true if it did. */
  tap(x: number, y: number): boolean {
    const from = this.dragFrom;
    this.dragFrom = null;
    if (from && this.drag && this.h.append?.() && Math.hypot(x - from.x, y - from.y) <= 10) {
      this.drag = null; // nothing moved: nothing is saved, and the tap takes the line out
      this.h.select(from.id, true);
      this.h.redraw();
      return true;
    }
    const t = this.tapPending;
    this.tapPending = null;
    if (!t || Math.hypot(x - t.x, y - t.y) > 10) return false;
    this.h.select(t.id, !!t.id);
    this.h.redraw();
    return true;
  }

  /** A press at screen (`x`, `y`). Picks up a fit point of the selected line, or selects the line there. Returns true when a fit point was picked up. */
  press(x: number, y: number, additive = false): boolean {
    this.pressed = [];
    this.tapPending = null;
    this.dragFrom = null;
    if (this.drag?.placing) {
      // the click that puts down a point placed from a grip's menu: it is saved when the button lifts
      this.drag.placing = false;
      setPlacement(null);
      this.move(x, y);
      return true;
    }
    const append = !additive && !!this.h.append?.();
    const sel = additive || (append && (this.h.ids?.().length ?? 0) > 1) ? undefined : this.selectedLine();
    const op = sel?.kind === 'callout' ? this.h.arrowOp?.(sel.id) : '';
    if (sel && op) {
      const screen = sel.points.map(this.h.toScreen);
      const spot = this.snapped(x, y, sel.id) ?? this.h.toWorld(x, y);
      const next = op === 'add' ? withArrow(sel.points, spot) : withoutArrow(sel.points, arrowAt(screen, x, y, handleReach() + 6));
      if (next) this.saveLeader(sel.id, next, sel.style);
      this.h.arrowDone?.();
      this.h.redraw();
      return true;
    }
    if (sel) {
      const i = nearestPoint(sel.points.map(this.h.toScreen), x, y, handleReach());
      if (i >= 0) {
        this.drag = { id: sel.id, index: i, points: sel.points.map((p) => [...p] as Pt), widths: sel.widths ? [...sel.widths] : null, stamp: isStampKind(sel.kind), leader: sel.kind === 'callout' };
        this.dragFrom = { id: sel.id, x, y };
        return true;
      }
      // a press on a midpoint bar puts a new vertex there and picks it up
      // (not on a touch screen, where a tap on a selected line takes it out of the selection: Add vertex is in the grip's menu)
      const bar = isStampKind(sel.kind) || append || coarse() ? null : gripAt(this.grips(), x, y, handleReach());
      if (bar && bar.kind === 'mid') {
        const r = startAction('add', bar, { points: sel.points, widths: sel.widths, straight: sel.straight }, !!sel.closed, this.h.toWorld(x, y));
        if (r.follow >= 0) {
          this.drag = { id: sel.id, index: r.follow, points: r.fit.points, widths: r.fit.widths, stamp: false, leader: false, straight: this.h.setStraight ? (r.fit.straight ?? '') : undefined, bar: { x, y } };
          this.hot = null;
          this.h.redraw();
          return true;
        }
      }
    }
    // a symbol's label note is picked up where it sits, selected or not
    if (!additive) for (const k of [...this.shown()].reverse()) {
      if (isPiece(k) || !k.text || k.points.length < 3 || !hitsLabelNote(k.kind, k.text, this.h.toScreen(k.points[0]) as [number, number], this.h.toScreen(k.points[1]) as [number, number], this.h.toScreen(k.points[2]) as [number, number], x, y, 5, leaderLook(k.style, this.h.paperPx?.()))) continue;
      this.h.select(k.id);
      this.drag = { id: k.id, index: 2, points: k.points.map((p) => [...p] as Pt), widths: k.widths ? [...k.widths] : null, stamp: true, leader: false };
      this.h.redraw();
      return true;
    }
    const lines = this.shown();
    const stack = linesAt(lines, this.h.toScreen, x, y, lineReach(), this.h.paperPx?.(), this.h.ornament);
    this.pressed = additive || append ? [] : [...new Set(stack.map((i) => lines[i].id))];
    if (append) {
      // a tap adds the line (or takes it out); a tap on nothing clears: decided when the finger lifts, so a pan changes nothing
      this.tapPending = { id: stack.length ? lines[stack[0]].id : '', x, y };
      return false;
    }
    if (stack.length) {
      this.h.select(lines[stack[0]].id, additive);
      this.h.redraw();
      return false;
    }
    if (!additive && (this.h.ids ? this.h.ids().length : this.h.selected())) this.h.select('');
    this.h.redraw();
    return false;
  }

  /** The lines that were under the last press, topmost first (empty after a press that picked up a point, added to the selection, or hit nothing); reading empties it. */
  takeStack(): string[] {
    const out = this.pressed;
    this.pressed = [];
    return out;
  }

  /** The lines the eraser and Trim see, in the view's own metres (lib/eraser-drag.ts): a locked layer's or trip's line
   *  keeps its `locked` mark, so it is never cut but still bounds a Trim (as AutoCAD lets a locked object be an edge). */
  erasable(): T[] {
    return this.shown().map((l) => (isPiece(l) ? { ...l, locked: true } : l));
  }

  /** Fits a drawn line again at another curve detail (1 to 10), as one edit. Returns true if it changed. */
  refitLine(id: string, detail: number): boolean {
    const line = this.shown().find((k) => k.id === id);
    if (!line || isPiece(line) || isStampKind(line.kind) || line.points.length < 3) return false;
    const f = refit(line.points, line.widths, !!line.closed, detail);
    if (f.pts.length === line.points.length && f.pts.every((p, i) => p[0] === line.points[i][0] && p[1] === line.points[i][1])) return false;
    this.h.commit(id, f.pts, f.widths);
    return true;
  }

  /** Lets go of a picked-up fit point without saving (a second finger arrived: it was a gesture). */
  cancel(): void {
    if (this.drag?.placing) setPlacement(null);
    this.drag = null;
    this.h.redraw();
  }

  /** Saves a leader's points and what its arrows are now fastened to, as one edit. */
  private saveLeader(id: string, points: Pt[], style: string | undefined) {
    if (!this.h.commitLeader) return this.h.commit(id, points, null);
    this.h.commitLeader(id, points, withAttach(style, attachOf(points, this.shown(), id)));
  }

  /** Moves the picked-up fit point; returns true while one is being moved. */
  move(x: number, y: number): boolean {
    if (!this.drag) return false;
    // a vertex pulled out of a midpoint bar only counts once the pointer has really moved
    if (this.drag.bar && Math.hypot(x - this.drag.bar.x, y - this.drag.bar.y) > BAR_DRAG_PX) this.drag.bar = undefined;
    const to = this.h.toWorld(x, y);
    if (this.drag.stamp && this.drag.index === 0 && !this.drag.leader) {
      // A symbol's insertion point carries the whole symbol, its size and turn handle with it.
      const dx = to[0] - this.drag.points[0][0];
      const dy = to[1] - this.drag.points[0][1];
      this.drag.points = this.drag.points.map((q) => [q[0] + dx, q[1] + dy] as Pt);
    } else if (this.drag.leader && this.drag.index !== 1) {
      // a leader's arrow snaps to another thing's point, and is then fastened to it
      this.drag.points[this.drag.index] = this.snapped(x, y, this.drag.id) ?? to;
    } else this.drag.points[this.drag.index] = (this.h.snap ? this.h.snap(x, y, this.drag.id) : null) ?? to;
    this.h.redraw();
    return true;
  }

  /** Lets go: saves the moved line. Returns true if a fit point was being moved. */
  release(): boolean {
    const d = this.drag;
    if (!d) return false;
    if (d.placing) return false; // still following the pointer from a grip's menu: only the press that places it ends that
    this.drag = null;
    if (d.bar) {
      // a click on a midpoint bar with no drag: nothing is added, nothing is saved
      this.h.redraw();
      return true;
    }
    if (d.leader && this.h.commitLeader) this.saveLeader(d.id, d.points, this.selectedLine()?.style);
    else this.h.commit(d.id, d.points, d.widths, d.straight);
    return true;
  }

  /** A double-click on the selected line adds a fit point there. Returns true if it did. */
  addPoint(x: number, y: number): boolean {
    const sel = this.selectedLine();
    if (!sel) return false;
    const screen = sel.points.map(this.h.toScreen);
    if (distanceToCurve(screen, x, y, !!sel.closed, sel.straight) > lineReach() + 3) return false;
    const { index, at } = insertionAt(screen, x, y, !!sel.closed);
    const points = [...sel.points];
    points.splice(index, 0, this.h.toWorld(at[0], at[1]));
    const widths = sel.widths ? [...sel.widths] : null;
    if (widths) widths.splice(index, 0, (widths[index - 1] + widths[index % widths.length]) / 2);
    // straight stretches go with the points: the stretch the new point lands on becomes two of what it was
    const flags = straightFlags(sel.straight, sel.points.length);
    if (flags.length) flags.splice(index, 0, flags[index - 1]);
    this.h.commit(sel.id, points, widths, flags.length && this.h.setStraight ? straightText(flags) : undefined);
    return true;
  }

  /** A right press at screen (`x`, `y`): the line there is selected (unless it already is) and a way to find the lines like it is returned. Null when no line is there. */
  contextAt(x: number, y: number): (() => string[]) | null {
    const lines = this.shown();
    const hit = topLineAt(lines, this.h.toScreen, x, y, lineReach(), this.h.paperPx?.(), this.h.ornament);
    if (hit < 0) return null;
    const line = lines[hit];
    const now = this.h.ids ? this.h.ids() : [this.h.selected()];
    if (!now.includes(line.id)) this.h.select(line.id);
    this.h.redraw();
    return () => [...new Set(lines.filter((k) => k.kind === line.kind && !isLocked(k)).map((k) => k.id))]; // a locked layer's lines are never picked
  }

  /** The words of the stamp (symbol, text or leader) at screen (`x`, `y`), with where they start on screen: what a double click edits. Null when none. */
  wordsAt(x: number, y: number): { id: string; text: string; kind: string; x: number; y: number; size: number; angle: number } | null {
    const lines = this.shown();
    const hit = topLineAt(lines, this.h.toScreen, x, y, lineReach(), this.h.paperPx?.(), this.h.ornament);
    if (hit < 0 || !isStampKind(lines[hit].kind)) return null;
    const l = lines[hit];
    const spot = stampEditSpot(l.kind ?? '', l.points.map((p) => this.h.toScreen(p) as [number, number]), leaderLook(l.style, this.h.paperPx?.()));
    return spot ? { id: l.id, text: l.text ?? '', kind: l.kind ?? '', ...spot } : null;
  }

  /** The ids of every line drawn in this view that may be picked (what Select All picks): never a locked one. */
  allIds(): string[] {
    return [...new Set(this.shown().filter((k) => !isLocked(k)).map((k) => k.id))];
  }

  /** Delete or Backspace removes the selected line; Escape lets go of it. Returns true if the key was used. */
  key(e: KeyboardEvent): boolean {
    if (e.key === 'Escape' && this.drag?.placing) {
      this.cancel(); // a point being placed from a grip's menu is dropped; the line stays selected
      return true;
    }
    const ids = this.h.ids ? this.h.ids() : this.h.selected() ? [this.h.selected()] : [];
    if (!ids.length) return false;
    if (e.key === 'Delete' || e.key === 'Backspace') {
      this.h.select('');
      for (const id of ids) this.h.remove(id);
      return true;
    }
    if (e.key === 'Escape') {
      this.h.select('');
      this.h.redraw();
      return true;
    }
    return false;
  }
}

/** How close, in pixels, a press must be to the end of an open line to carry that line on. */
export const PICKUP_REACH = 12;

/**
 * Whether a stroke (in screen pixels) ends back on its own start, as the object snap would land it there: then it is
 * drawn as a closed loop, without needing Close curve. A stroke that never got farther from its start than three
 * reaches is a scribble or a tap, not a loop, and stays open.
 */
export function endsOnItsStart(pts: Pt[], reach = scaled(PICKUP_REACH)): boolean {
  if (pts.length < 3) return false;
  const [x0, y0] = pts[0], [x1, y1] = pts[pts.length - 1];
  if (Math.hypot(x1 - x0, y1 - y0) > reach) return false;
  return pts.some(([x, y]) => Math.hypot(x - x0, y - y0) > reach * 3);
}

/** The open line of kind `kind` with an end near screen (`x`, `y`): which line, which end, where on screen. */
export function endpointNear<T extends EditableLine>(lines: T[], kind: string, toScreen: (p: Pt) => Pt, x: number, y: number, reach = scaled(PICKUP_REACH)): { line: T; atStart: boolean; at: Pt } | null {
  if (kind === 'name') return null; // a passage name is words along a curve: never carried on
  let best: { line: T; atStart: boolean; at: Pt } | null = null;
  let bestD = reach;
  for (const line of lines) {
    if (line.closed || line.kind !== kind || line.points.length < 2 || isLocked(line) || isPiece(line)) continue; // a locked layer's line is never carried on
    for (const atStart of [false, true]) {
      const at = toScreen(atStart ? line.points[0] : line.points[line.points.length - 1]);
      const d = Math.hypot(at[0] - x, at[1] - y);
      if (d <= bestD) {
        bestD = d;
        best = { line, atStart, at };
      }
    }
  }
  return best;
}

/**
 * A new stroke (as fit points) carried on from an end of an existing open line: the line's own end
 * point is where the new stroke joins, so there is never a gap. Drawn away from the start, the
 * new points go in front, in the order they will run along the line.
 */
export function joinFit(line: EditableLine, fit: { pts: Pt[]; widths: number[] | null }, atStart: boolean): { pts: Pt[]; widths: number[] | null } {
  const added = fit.pts.slice(1);
  const addedW = fit.widths ? fit.widths.slice(1) : null;
  const useWidths = line.widths !== null || fit.widths !== null;
  const own = line.widths ?? line.points.map(() => 1);
  const ownNew = addedW ?? added.map(() => 1);
  if (atStart) {
    return { pts: [...added.reverse(), ...line.points], widths: useWidths ? [...ownNew.reverse(), ...own] : null };
  }
  return { pts: [...line.points, ...added], widths: useWidths ? [...own, ...ownNew] : null };
}
