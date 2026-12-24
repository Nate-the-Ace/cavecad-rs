// Previous shot (spec docs/superpowers/specs/2026-12-23-phone-cave-mode-design.md, decisions 4, 11, 12): it steps back
// through the open trip's shots one at a time, in order, and removes nothing. On a shot a person may change From / To,
// Leg / Splay (cave_notebook::revise_shot) and a typed note (the notebook's note on the shot), each one step in the
// notebook's history. A shot arriving while someone looks back does not move them: `fresh` counts the new ones.
import { engine, type ShotDetail } from './engine';
import { cave, changed } from './cave.svelte';
import { changedShots, reviewStep } from './shot-review';

export const review = $state({
  /** Looking back: the shot shown (its id), '' while live. */
  shot: '',
  /** How many shots the trip had when looking back started. */
  had: 0,
  error: '',
});

/** The open trip's shots in survey order (ids). */
export function tripShots(): string[] {
  if (!cave.trip) return [];
  try {
    return (engine.notebookPage(cave.trip)?.rows ?? []).filter((r) => r.kind === 'shot' && r.shot).map((r) => r.shot as string);
  } catch {
    return [];
  }
}

/** One shot as Previous shot shows it, or null. */
export function shotAt(id: string): ShotDetail | null {
  try {
    return id ? engine.shotDetail(id) : null;
  } catch {
    return null;
  }
}

/** Previous shot: back one (from live, the newest shot). Nothing when there is none further back. */
export function previousShot(): void {
  const all = tripShots();
  const to = reviewStep(all, review.shot, -1);
  if (!to) return;
  if (!review.shot) review.had = all.length;
  review.error = '';
  review.shot = to;
}

/** Next shot: forward one; past the newest goes back to live. */
export function nextShot(): void {
  const to = reviewStep(tripShots(), review.shot, 1);
  review.error = '';
  review.shot = to;
}

/** Latest: back to live. */
export function latest(): void {
  review.shot = '';
  review.error = '';
}

/** Renames From / To, or switches Leg / Splay (an empty `to`): one step in the notebook. False with the reason in `error`. */
export function revise(from: string, to: string): boolean {
  if (!review.shot) return false;
  const r = engine.notebookReviseShot(review.shot, from, to);
  if (r.startsWith('error')) {
    review.error = r.replace(/^error: /, '').replace(/^Invalid\("(.*)"\)$/, '$1');
    return false;
  }
  review.error = '';
  changed();
  return true;
}

/** The shot's typed note. */
export function setNote(text: string): void {
  if (!review.shot) return;
  const r = engine.notebookSetNote(review.shot, text);
  review.error = r.startsWith('error') ? r.replace(/^error: /, '') : '';
  changed();
}

/** A shot another phone changed: what it was, who changed it, for Look and Revert on the X1 phone. */
export interface ShotFlag {
  shot: string;
  by: string;
  before: { from: string; to: string; splay: boolean; note: string };
}

export const flags = $state<{ list: ShotFlag[] }>({ list: [] });

/** Before another phone's ops are applied: the shots they change, as they were (called by the phone link). */
export function noteIncoming(ops: string, by: string): void {
  const ids = changedShots(ops, (id) => !!shotAt(id));
  for (const id of ids) {
    if (flags.list.some((f) => f.shot === id)) continue; // the first change keeps what it was before
    const s = shotAt(id);
    if (s) flags.list = [...flags.list, { shot: id, by, before: { from: s.from, to: s.to, splay: s.splay, note: s.note } }];
  }
}

/** Look: the flagged shot in Previous shot. */
export function lookAt(f: ShotFlag): void {
  if (!review.shot) review.had = tripShots().length;
  review.shot = f.shot;
}

/** Revert: the shot's ends, kind and note as they were before the other phone changed them. */
export function revert(f: ShotFlag): void {
  engine.notebookReviseShot(f.shot, f.before.from, f.before.splay ? '' : f.before.to);
  engine.notebookSetNote(f.shot, f.before.note);
  flags.list = flags.list.filter((x) => x.shot !== f.shot);
  changed();
}

/** Keep the change: the flag goes. */
export function keepChange(f: ShotFlag): void {
  flags.list = flags.list.filter((x) => x.shot !== f.shot);
}
