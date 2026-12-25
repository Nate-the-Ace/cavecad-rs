// The style a line is drawn with while a slider is dragged for it (spec 2026-12-13-ribbon-registry, decision 4):
// the live one when there is one for that line, else what it has. Engine-free, so it is tested in Node.

/** Live styles by line id. */
export type LiveStyles = Record<string, string>;

/** The style to draw line `id` with: its live style while one is set, else `stored`. */
export function pickStyle(live: LiveStyles, id: string | undefined, stored: string | undefined): string {
  return id !== undefined && Object.prototype.hasOwnProperty.call(live, id) ? live[id] : (stored ?? '');
}

/**
 * A slider is let go: the dragged values without `id`, and the value to save (null when there is none: nothing was being
 * dragged, or it is back on `held`, what the picked things hold alike; null `held` is VARIOUS). Letting go tells of itself more
 * than once (the pointer, the key, `change`, `blur`), so only the first saves. It may not wait for `change`: once the slider
 * has been put back on the stored value, the browser sees no change to tell of.
 */
export function letGo(drag: Record<string, number>, id: string, held: number | null): { drag: Record<string, number>; save: number | null } {
  if (!Object.prototype.hasOwnProperty.call(drag, id)) return { drag, save: null };
  const { [id]: v, ...rest } = drag;
  return { drag: rest, save: v === held ? null : v };
}
