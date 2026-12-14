// The style a line is drawn with while a slider is dragged for it (spec 2026-12-13-ribbon-registry, decision 4):
// the live one when there is one for that line, else what it has. Engine-free, so it is tested in Node.

/** Live styles by line id. */
export type LiveStyles = Record<string, string>;

/** The style to draw line `id` with: its live style while one is set, else `stored`. */
export function pickStyle(live: LiveStyles, id: string | undefined, stored: string | undefined): string {
  return id !== undefined && Object.prototype.hasOwnProperty.call(live, id) ? live[id] : (stored ?? '');
}
