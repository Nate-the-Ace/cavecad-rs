// Freeze: hides what is selected by switching off its type in the Map menu's own list (the shared view filter in
// cave.svelte.ts), the way freezing a layer does in other CAD programs. Nothing is stored on the drawing: it is the
// same switch as the tick box in the Map menu, so ticking it there (or Thaw all) brings the type back.
// This file is the pure part: which of the filter's type keys a selection stands for.

/** A thing picked from the survey, as `cave.picks` holds it. */
export interface PickedThing {
  kind: string;
  id: string;
}

/** The Map menu's type key for each kind of survey pick that has one (crates/cave-style's survey block). */
const PICK_KEYS: Record<string, string> = { station: 'station', leg: 'centerline', splay: 'splay' };

/**
 * The type keys Freeze switches off for a selection: each selected line's own type (`wall`, `sym-pit`, `fill-sand`),
 * and the survey's type for a picked station, leg or splay. Each once, in the order met; a pick with no type of its
 * own (a scan, the rock halo) adds none.
 */
export function freezeKeys(lineKinds: (string | undefined)[], picks: PickedThing[]): string[] {
  const out: string[] = [];
  const add = (k: string | undefined) => {
    if (k && !out.includes(k)) out.push(k);
  };
  for (const k of lineKinds) add(k);
  for (const p of picks) add(PICK_KEYS[p.kind]);
  return out;
}

/** One Freeze or Thaw all: what was hidden before and after, and the cave's revision when it was done. */
export interface ViewStep {
  before: string[];
  after: string[];
  rev: number;
}

/**
 * Undo and redo for Freeze and Thaw all. They change what is shown, not the cave, so the engine's own history does not
 * hold them; this does, so Undo takes back a Freeze like anything else. A step can be undone (or redone) while the
 * cave has not been edited since it was made (`rev`, the engine's revision, is the same): after an edit, Undo is for
 * that edit, and the steps before it are let go rather than undone out of order.
 */
export class ViewHistory {
  private done: ViewStep[] = [];
  private undone: ViewStep[] = [];

  /** Remembers a step just made. Nothing to remember when it changed nothing. */
  record(before: string[], after: string[], rev: number): void {
    if (before.length === after.length && before.every((k) => after.includes(k))) return;
    this.done.push({ before: [...before], after: [...after], rev });
    this.undone = [];
  }

  /** True when the last step can be undone at this revision. */
  canUndo(rev: number): boolean {
    return this.done.length > 0 && this.done[this.done.length - 1].rev === rev;
  }

  /** True when an undone step can be redone at this revision. */
  canRedo(rev: number): boolean {
    return this.undone.length > 0 && this.undone[this.undone.length - 1].rev === rev;
  }

  /** Undoes the last step: what to hide again (its `before`), or null when there is none for this revision (stale steps are dropped). */
  undo(rev: number): string[] | null {
    if (!this.canUndo(rev)) {
      this.done = [];
      return null;
    }
    const step = this.done.pop()!;
    this.undone.push(step);
    return [...step.before];
  }

  /** Redoes the step last undone: what is hidden after it, or null when there is none for this revision. */
  redo(rev: number): string[] | null {
    if (!this.canRedo(rev)) {
      this.undone = [];
      return null;
    }
    const step = this.undone.pop()!;
    this.done.push(step);
    return [...step.after];
  }
}
