// A placed scan as a thing that can be picked: which trip it is linked to, which view it is placed in
// (`map`, `profile:<run>`, `section:<station>`) and which page (with its piece mark for a second sketch).
// Joined by a tab, which a scan path can never hold (paths with control characters are refused).

/** One placed scan in one view. */
export interface ScanRef {
  trip: string;
  view: string;
  path: string;
}

/** A scan's pick id. */
export const scanRefId = (r: ScanRef): string => `${r.trip}\t${r.view}\t${r.path}`;

/** What stands in for the trip in the pick id of a sketch made in Trim & Place: its `path` is then the sketch's id. */
export const SKETCH = 'sketch';

/** A placed scan's pick id in a view, as the engine lists it (a sketch from Trim & Place, or a scan placed before). */
export const placedRef = (p: { trip: string; path: string; piece?: number; sketch?: string }, view: string): string =>
  scanRefId(p.sketch ? { trip: SKETCH, view, path: p.sketch } : { trip: p.trip, view, path: piecePath(p.path, p.piece) });

/** A pick id back into its scan, or null when it is not one. */
export function parseScanRef(id: string): ScanRef | null {
  const parts = id.split('\t');
  if (parts.length !== 3 || parts.some((p) => !p)) return null;
  return { trip: parts[0], view: parts[1], path: parts[2] };
}

/** The path a placement names: its page, with `|#<n>` for a second, third... sketch on it (as the engine keys it). */
export const piecePath = (path: string, piece: number | undefined): string => (piece && piece > 1 ? `${path}|#${piece}` : path);
